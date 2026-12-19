"""Run the real receiver on a generated H.264 fixture and check the window it draws.

Only AirBridge's own window is captured, through PrintWindow; QA images are
saved under the ignored tools/ui-qa. Pages without a stream (landing, settings,
menus) are rendered offscreen by `cargo test render_pages -- --ignored`.
"""
import ctypes
from ctypes import wintypes
from pathlib import Path
import os
import struct
import subprocess
import tempfile
import time
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
QA = Path(__file__).resolve().parent / 'tools/ui-qa'
QA.mkdir(parents=True, exist_ok=True)
CLASS = 'AirBridge.Rust.Receiver'
user = ctypes.WinDLL('user32', use_last_error=True)
gdi = ctypes.WinDLL('gdi32')
user.FindWindowExW.argtypes = [wintypes.HWND, wintypes.HWND, wintypes.LPCWSTR, wintypes.LPCWSTR]
user.FindWindowExW.restype = wintypes.HWND
user.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user.IsWindowVisible.argtypes = [wintypes.HWND]
user.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.UINT]
user.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user.GetMenu.argtypes = [wintypes.HWND]
user.GetDC.argtypes = [wintypes.HWND]
user.GetDC.restype = wintypes.HDC
user.ReleaseDC.argtypes = [wintypes.HWND, wintypes.HDC]
user.PrintWindow.argtypes = [wintypes.HWND, wintypes.HDC, wintypes.UINT]
gdi.CreateCompatibleDC.argtypes = [wintypes.HDC]
gdi.CreateCompatibleDC.restype = wintypes.HDC
gdi.CreateCompatibleBitmap.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int]
gdi.CreateCompatibleBitmap.restype = wintypes.HBITMAP
gdi.SelectObject.argtypes = [wintypes.HDC, wintypes.HGDIOBJ]
gdi.SelectObject.restype = wintypes.HGDIOBJ
gdi.GetDIBits.argtypes = [wintypes.HDC, wintypes.HBITMAP, wintypes.UINT, wintypes.UINT, ctypes.c_void_p, ctypes.c_void_p, wintypes.UINT]
gdi.DeleteObject.argtypes = [wintypes.HGDIOBJ]
gdi.DeleteDC.argtypes = [wintypes.HDC]


def own_window(pid):
    # Only the window of the test's own process: a running AirBridge has the
    # same class and must never receive the test's input or WM_CLOSE.
    handle = None
    while True:
        handle = user.FindWindowExW(None, handle, CLASS, None)
        if not handle:
            return None
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(handle, ctypes.byref(owner))
        if owner.value == pid:
            return handle


def window():
    end = time.monotonic() + 15
    while time.monotonic() < end:
        handle = own_window(child.pid)
        if handle and user.IsWindowVisible(handle):
            return handle
        if child.poll() is not None:
            raise RuntimeError(f'Receiver exited {child.returncode}')
        time.sleep(.1)
    raise RuntimeError(f'Window missing: {CLASS}')


def bounds(handle):
    rect = wintypes.RECT()
    assert user.GetWindowRect(handle, ctypes.byref(rect))
    return rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top


def capture(handle, name):
    _, _, width, height = bounds(handle)
    screen = user.GetDC(None)
    dc = gdi.CreateCompatibleDC(screen)
    bitmap = gdi.CreateCompatibleBitmap(screen, width, height)
    old = gdi.SelectObject(dc, bitmap)
    try:
        # PW_RENDERFULLCONTENT: the composited GPU surface of this window only.
        assert user.PrintWindow(handle, dc, 2), 'PrintWindow failed'
        gdi.SelectObject(dc, old)
        header = ctypes.create_string_buffer(40)
        struct.pack_into('<IiiHHIIiiII', header, 0, 40, width, -height, 1, 32, 0, width * height * 4, 0, 0, 0, 0)
        pixels = ctypes.create_string_buffer(width * height * 4)
        assert gdi.GetDIBits(dc, bitmap, 0, height, pixels, header, 0) == height
        image = Image.frombytes('RGB', (width, height), pixels.raw, 'raw', 'BGRX')
        image.save(QA / name)
        return image
    finally:
        gdi.DeleteObject(bitmap)
        gdi.DeleteDC(dc)
        user.ReleaseDC(None, screen)


def close(handle):
    user.PostMessageW(handle, 0x10, 0, 0)
    return child.wait(timeout=10)


running = subprocess.run(['tasklist', '/FI', 'IMAGENAME eq AirBridge.exe', '/NH'], capture_output=True, text=True).stdout
if 'AirBridge.exe' in running:
    raise SystemExit('Close the running AirBridge before starting this test.')
profile = tempfile.TemporaryDirectory(prefix='airbridge-ui-')
env = os.environ.copy()
env['APPDATA'] = str(Path(profile.name) / 'settings')
env['LOCALAPPDATA'] = str(Path(profile.name) / 'local')
env['AIRBRIDGE_ROOT'] = str(Path(profile.name) / 'runtime')
fixture = str(Path(__file__).parent / 'fixtures' / os.environ.get('AIRBRIDGE_TEST_FIXTURE', 'test.h264'))
child = subprocess.Popen([str(ROOT / 'AirBridge.exe'), '--receiver', '--preview-fixture', fixture], env=env)
try:
    receiver = window()
    assert not user.GetMenu(receiver), 'The glass toolbar replaces the legacy menu bar'
    shell = ctypes.WinDLL('shell32')
    shell.ExtractIconExW.argtypes = [wintypes.LPCWSTR, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, wintypes.UINT]
    assert shell.ExtractIconExW(str(ROOT / 'AirBridge.exe'), -1, None, None, 0) == 1, 'EXE must contain the app icon'
    user.SetWindowPos(receiver, None, 120, 90, 1000, 760, 0x0014)
    time.sleep(2.5)
    image = capture(receiver, 'qa-rust-video.png')
    colors = image.resize((32, 32)).getcolors(4096) or []
    assert len(colors) > 8, 'The fixture must be on screen, not an empty window'
    log = (Path(env['AIRBRIDGE_ROOT']) / 'logs/rust-receiver.log').read_text(errors='replace')
    for line in log.splitlines():
        if any(tag in line for tag in ('rendering on', 'adapter ', 'GPU video', 'sharing failed', 'display video format', 'panic:')):
            print(line)
    assert 'rendering on' in log, 'The window must render through rust-glass'
    assert 'video progress' in log, 'The fixture must reach the presentation worker'
    def key(vk):
        scan = user.MapVirtualKeyW(vk, 0)
        user.PostMessageW(receiver, 0x100, vk, 1 | (scan << 16))
        time.sleep(.08)
        user.PostMessageW(receiver, 0x101, vk, 0xc0000001 | (scan << 16))
        time.sleep(.65)

    user.GetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int]
    normal = bounds(receiver)
    key(0x50)
    compact = bounds(receiver)
    print('PiP bounds', compact)
    assert user.GetWindowLongW(receiver, -20) & 8, 'PiP must be topmost'
    user.GetClientRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
    client = wintypes.RECT()
    assert user.GetClientRect(receiver, ctypes.byref(client))
    print('client',client.right,client.bottom)
    assert (client.right, client.bottom) == compact[2:], 'PiP must be borderless'
    assert max(compact[2:]) < max(normal[2:])
    capture(receiver, 'qa-pip.png')
    user.PostMessageW(receiver, 0x20a, 120 << 16, 0)
    time.sleep(.45)
    assert max(bounds(receiver)[2:]) > max(compact[2:]), bounds(receiver)
    key(0x1b)
    assert bounds(receiver) == normal, bounds(receiver)
    assert not user.GetWindowLongW(receiver, -20) & 8
    print('PASS: borderless topmost PiP, wheel resize, Escape restores window')

    user.SetWindowPos(receiver, None, 230, 150, 900, 720, 0x0014)
    time.sleep(.6)
    assert close(receiver) == 0, 'Closing the window must exit normally'
    print('PASS: real receiver, GPU fixture on screen, embedded icon, no legacy menu, normal close')

    child = subprocess.Popen([str(ROOT / 'AirBridge.exe'), '--receiver', '--loopback', '--no-mdns', '--port', '0'], env=env)
    receiver = window()
    time.sleep(1.0)
    assert bounds(receiver) == (230, 150, 900, 720), f'Placement must survive restart: {bounds(receiver)}'
    capture(receiver, 'qa-rust-landing.png')
    assert close(receiver) == 0
    print('PASS: window placement is saved on close and restored on start')
finally:
    if child.poll() is None:
        child.terminate()
        child.wait(timeout=5)
    profile.cleanup()
