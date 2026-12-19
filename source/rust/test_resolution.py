"""Check the actual advertised resolution in default Auto and saved manual modes."""
from pathlib import Path
import os
import plistlib
import socket
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
with tempfile.TemporaryDirectory(prefix='airbridge-resolution-') as directory:
    env = os.environ.copy()
    env['AIRBRIDGE_ROOT'] = directory
    env['APPDATA'] = str(Path(directory)/'settings')
    env['LOCALAPPDATA'] = str(Path(directory)/'local')
    settings = Path(env['APPDATA'])/'AirPlay-Windows/settings.ini'
    settings.parent.mkdir(parents=True)
    for mode,expected,fps in [(None,(4096,4096),60),('0',(1440,3200),120),('1',(4096,4096),120),('0',(1440,3200),30)]:
        settings.write_text(f'max_fps={fps}\nmirror_width=1440\nmirror_height=3200\n'+('' if mode is None else f'mirror_auto_resolution={mode}\n'),encoding='utf-8')
        with socket.socket() as reservation:
            reservation.bind(('127.0.0.1',0))
            port = reservation.getsockname()[1]
        child = subprocess.Popen([str(ROOT/'AirBridge.exe'),'--receiver','--headless','--loopback','--no-mdns','--port',str(port),'--duration-seconds','10'],env=env)
        try:
            deadline = time.monotonic()+5
            while True:
                try:
                    connection = socket.create_connection(('127.0.0.1',port),timeout=1)
                    break
                except OSError:
                    if child.poll() is not None or time.monotonic()>=deadline:raise
                    time.sleep(.05)
            with connection, connection.makefile('rb') as reader:
                def request(route, seq, body=b''):
                    head = f'{route} RTSP/1.0\r\nCSeq: {seq}\r\n'
                    if body:
                        head += f'Content-Type: application/x-apple-binary-plist\r\nContent-Length: {len(body)}\r\n'
                    connection.sendall((head+'\r\n').encode()+body)
                    status = reader.readline()
                    assert b'200' in status, status
                    headers = {}
                    while (line := reader.readline()) != b'\r\n':
                        if not line:
                            raise RuntimeError('Truncated response')
                        key, value = line.decode().split(':', 1)
                        headers[key.lower()] = value.strip()
                    return plistlib.loads(reader.read(int(headers['content-length'])))

                def check(seq, size):
                    display = request('GET /info', seq)['displays'][0]
                    assert display['maxFPS'] == min(fps,60), display
                    assert abs(display['refreshRate'] - 1/60) < 1e-8, display
                    assert (display['width'],display['height']) == size, display
                    assert (display['widthPixels'],display['heightPixels']) == size, display

                check(1, expected)
                for i,(model,side) in enumerate([('iPhone18,3',2622),('iPad17,3',2752),('unknown',4096)]):
                    body = plistlib.dumps({'model': model}, fmt=plistlib.FMT_BINARY)
                    request('SETUP rtsp://127.0.0.1/1', 2+i*2, body)
                    check(3+i*2, expected if mode == '0' else (side,side))
            print(f'PASS: mode={mode or "default Auto"} advertises {expected[0]} x {expected[1]} at maxFPS={min(fps,60)}')
        finally:
            if child.poll() is None:child.terminate()
            child.wait(timeout=5)
