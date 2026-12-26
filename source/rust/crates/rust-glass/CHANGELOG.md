# Changelog

All notable changes are listed here. Format: Keep a Changelog.

## [Unreleased]

## [0.5.0] - 2026-12-25

### Added
- `Theme::dates` and `DateStyle` set how the date and time pickers write: the names of the months and days, the first day of the week, and a 12 hour clock with a wheel for the half of the day.
- The color area of the color picker takes the keyboard focus, the arrow keys and screen readers.
- Glass Studio, the companion app, `cargo run --release -p glass-studio`: a tile for every component, drawn live, that opens on the component at full size with the code that draws it, a table of its options and switches for light and dark, desktop and touch, and enabled and disabled.
- Glass Studio: the preview is as high as its component needs, which leaves more room for the code and the modifiers below it.
- Glass Studio: code can be selected by letter, word and line with the mouse, with two taps of a finger and with Shift and the arrow keys, and copied with Ctrl+C or a context menu.
- Glass Studio: groups, component names, descriptions and headings use the terms of SwiftUI and the Human Interface Guidelines, and the search also finds a component by its other names, such as switch or dropdown.
- Glass Studio asks where to save an export and which file to load, with the file dialogs of the system. It accepts only `.rs` files with valid Rust and a theme in them, and says what is wrong with any other.
- `Thumbnail` draws a whole window in miniature inside another layout, such as a page in an overview.
- `Context::move_focus_to` moves the keyboard focus to a widget and scrolls it into view.
- `ContextMenu::lift` raises the target itself out of the page with its menu growing out of it, as the address bar of iOS 27 Safari does, with the size, motion and dimming measured there.
- `TabBar::search` puts a round search button beside the tabs that stretches into a field over them, with a close button that parts from its end like a drop, measured on iOS 27 Photos. `TabBarResponse::searching` says when it is open.
- `WheelPicker` with `WheelColumn`s: rows on a turning wheel with a lens over the chosen one, that can be dragged, thrown, clicked and stepped with the arrow keys, measured on iOS 27.
- `DatePicker` shows a calendar whose title turns into month and year wheels, `TimePicker` picks an hour and a minute, and `DateTimeRow` opens either below a settings row. They edit the new `Date` and `Time`.
- A finger drags scroll areas: content follows it, glides on after the release and gives at the ends, with the bounce of iOS 27. A press stops a glide without a click.
- `ScrollArea::refresh` checks for new content when the list is pulled down, as in iOS 27 Mail: the petals of the spinner appear with the pull, the list stays down while the refresh runs, and the large title moves along.
- `PageDots` shows which of several pages is open, on glass, with the size, springs and light of iOS 27 Weather. A click steps, a drag runs through the pages, and the first page can show an icon.
- `SwipeActions` puts actions behind a row, with the look and motion of iOS 27 Mail: buttons grow as a drag or a touchpad uncovers them, a long swipe picks the one at the edge, and the rows below close over a deleted one. The Inbox page of the showcase uses it.
- `Icon::Flag`, `Icon::Clock` and `Icon::Location`.
- `MenuItem::submenu` opens a menu inside a menu, with the look and motion of iOS 27 Safari: the row lifts into a brighter panel, its chevron turns, and the menu steps back and dims. It works in menu buttons, context menus and previews, and from the keyboard.
- Showcase: a Calendar page with groups of bar buttons in the navigation bar and the toolbar, and a menu and a search that grow out of them.
- `NavigationBar::group` and `Toolbar::group` put several items on one piece of glass, with the spacing of iOS 27 Calendar and Photos. A press lights the whole group, and a menu from one of its items takes the whole glass. `GlassSource` holds up to eight icons and the point an overlay sets off from.
- `Sheet::detents` lets a sheet stop at several sizes, `Detent::Height`, `Medium` and `Large`, measured on iOS 27 Maps: it floats when small, turns solid and dims the content behind it at the large size, and a flick goes on to the next stop. `Sheet::persistent` keeps it open.
- `Slider::ticks` draws tick marks below the track, such as the ends and the middle of a balance slider. The marks of `Slider::step` moved there too, as on iOS 27, and the thumb stops over the first and the last one.
- `Material::shadow_hollow` lets only the edge of clear glass cast a shadow, which also shows inside the glass.
- `Ui::reorder` tells equal items apart in one pass, which keeps long lists fast.
- Masks nested more than eight deep all apply.
- Links open only for `http` and `https`, with unsafe characters encoded. Password fields turn the input method off.
- Long labels in tables, menus, toggles, checkboxes, lists, toasts and window titles end in an ellipsis inside their widget.
- Menus, combo boxes and confirmations work from the keyboard: the arrow keys, Home and End move between the rows, typing goes to a row, and Up or Down opens a menu button. The focus stays in an open popup and returns to its button.
- Enter presses the primary button of an alert. The key that opened an alert does not answer it.
- Stepper, split button and the title buttons of a window take the keyboard focus. Disabled widgets are out of its reach.
- The color well tells screen readers its full color.
- `Event::PointerCancel` ends a press without a click. Losing the window focus does the same, and only the first finger moves the pointer.
- A held key repeats as `Event::KeyRepeat`, and `Input::key_once` ignores repeats.
- A covered window no longer redraws at full speed, and backdrops unused for a while are freed.
- The window recovers when the graphics device is lost, for example after a driver update. `App::images_lost` is called so the app can add its images again.
- Images of any size are accepted: larger ones than the GPU takes are stored smaller, and removed or empty ones draw nothing.
- Numbers such as NaN, zero or a reversed range no longer panic in any widget, and very large text and icons are drawn scaled up.
- `Material::across_dispersion` lets colors part along the outline.
- The held tab selection has the size, dark outline, bright strip and color stripes of the iOS 27 clip, and the bar fills its maximum width.
- The bench measures everything three times and keeps the fastest.
- The window takes its minimum size from its content. Every layout adds up the smallest size its widgets take with nothing going out of it, `Ui::minimum`: buttons and segmented controls down to the first letter of each label and an ellipsis, wrapping text down to its longest word, sliders and text fields down to 80 points, a scroll area down to one row along the way it scrolls. `Panel` and `region` report theirs with `Context::report_container`, and `Context::min_window_size` is the smallest window that keeps every one of them at its minimum, learned from each resize for how each container follows the window.
- `Ui::allocate_min`, `Ui::allocate_fixed` and `Ui::allocate_response_min` take space for a widget that still works down to a smaller size, or not at all; `Ui::min_size` and `Panel::min_size` set the minimum of a container; `Ui::text_min_width` is the narrowest a text gets.
- `Vec2` can be indexed by axis: `v[0]` is `x` and `v[1]` is `y`.
- Glass Studio in place of the Material Lab: a slider for every number of the four materials of the theme, the theme's transparency, accent, appearance, contrast, transparency and motion settings, a live preview on a button, a switch, a slider, a segmented control, a combo box, a tab bar and a lens, and Export as Rust, Copy and Load. The export is a Rust file with `material()` and `theme()` that leaves out every value that matches the preset or `Theme::default()`, and Load reads such a file back. A test compiles an exported file.
- `TextStyle::truncate` keeps text to one line of a width and ends it in an ellipsis.
- `Ui::bottom` pins content to the bottom of a layout and leaves the space above it to what comes after.
- `TabBar::max_width`: the tabs move closer together when the bar has less room than on a phone.
- `Icon::ChevronsRight`, the overflow button of bars.
- `--sizes DIR` in the showcase renders every page at 480 by 360, 720 by 520 and 1000 by 640 points.
- `Sheet`, the builder behind `sheet`: `size`, `within` for the area it sits in, `gap` to the bottom edge, `corner`, `opaque` for the solid look of a sheet at full height, and `from` to grow it out of the button that opened it and back, with the motion of iOS 27 Mail.
- `GlassSource` describes the glass of a control for an overlay that grows out of it, and `BarResponse::source` gives it for every bar button. `Context::take_glass` and `Context::glass_taken` hand the glass of a control to such an overlay and back; bar buttons leave out their glass and icon while it is taken.
- `Icon::ArrowUp`.
- `confirmation` asks before an action in a glass panel that grows out of the button that asked, with a message and a button for each `Action`, as the delete confirmation of iOS 27 Photos does. It is 234 points wide, as measured there, and runs on the motion of menus: the glass of the button pinches into a drop that swells into the panel.
- `PopupFrom::Source` grows a popup out of the glass of another control, such as a toolbar button, shows its icon as the glass sets off and lands, and takes the glass over with `Context::take_glass`. `GlassSource` converts into it.
- `ContextMenu`, the builder behind `context_menu`, with `preview` for a context menu that lifts its target into a larger preview over a dimmed window, with the menu growing in below it from its corner, as on iOS 27 Photos. Measured there at 120 fps: the preview moves on a spring of 0.245 seconds at 0.79 damping, sits 17 points above the menu, has 23 point corners, and the window dims to half its brightness. `ContextMenu::shown` tells the target to leave itself out meanwhile, and `ContextMenu::close` closes the menu.
- `MenuPalette`, a row of icon buttons with captions at the top of a menu, and `MenuItem::chevron` for an item that leads to more choices, as in the menus of iOS 27 Photos.
- The album covers of the Player page have a context menu with a preview, a palette row, sections and a chevron item. `--capture` renders it as `preview_open` and `preview_close`.
- `TabBar::accessory` keeps room for an accessory such as a mini player above the bar, `TabBar::minimize_on_scroll` and `TabBar::minimized` shrink the bar into a round button, and `TabBar::search_tab` splits the last tab off into its own button, as in iOS 27 Music. `TabBar::show` returns a `TabBarResponse` with where to draw the accessory; `show_at` still returns whether the selection changed.
- The Player page puts its mini player on the tab bar: it drops into the row as the songs scroll down, with only the title and play, and rises again when they scroll back. `--capture` renders it as `tabs_minimize` and `tabs_expand`.
- `BarItem::Spacer`, flexible room in a toolbar, so its buttons can sit at both ends and in the middle as in the Select mode of iOS 27 Mail.
- The Inbox page has a Select mode, as in Mail: check circles on the rows, Select All and Deselect All, and a toolbar that marks, archives, and moves to the Trash after a confirmation that grows out of the trash button. `--phone` renders it in `delete-light`.
- The compose button of the Inbox page opens a New Message sheet that grows out of it, and `--phone` renders it frame by frame in `compose-light` to lay over the recording of Mail.
- `--exact DIR` in the showcase checks that frames drawn in part match frames drawn in full on every page, and writes a picture of any difference.
- `GlassContainer` draws the glass of its content as one surface. Close pieces are bridged by a liquid neck, new glass springs out of its neighbour and leaving glass springs back into it, and a neck stretches until it snaps. Glass further away forms and fades with `Glass::presence`. Icons and labels move and fade with their glass. `Theme::reduce_motion` removes the stretch.
- `GlassContainer::union` joins glass into one shape around all of its members, at any distance.
- `Glass::id` keeps the identity of glass inside a container from frame to frame; without it the id of the widget is used. `Glass::DEFAULT_FUSE` is the default of `Glass::fuse` and of the container spacing.
- `Fill` and `Ui::spacer`: space or content that takes an equal share of what is left of a row or a column, each within its own minimum and maximum. The share is measured in the frame before, and the frame is laid out again before it is shown when it changed.
- `Ui::concentric` returns corners that share their center with the corners of the card, glass panel or `Panel` around them, each corner worked out on its own, and `Ui::container_shape` sets that shape for other containers.
- `Corner::Each` gives each corner a radius of its own, for fills, masks and glass alike.
- `Rect::distance`, the gap between two rectangles.
- `GlassShapes`, the list behind `Glass::shapes`.
- The Buttons page of the showcase has a glass container whose buttons flow in and out, with a control for its spacing, and the Settings page a row for the dialog button order. `--capture` renders the container as it opens and closes.
- `Platform`, `Idiom` and `ButtonOrder`, and the theme settings built on them: `Theme::platform`, `Theme::idiom`, `Theme::button_order` and `Theme::long_press`. Each starts from the platform the app is built for and can be changed at any time; `Theme::set_platform` switches the platform together with its button order. The Settings page of the showcase previews each platform and idiom.
- A press held still for `Theme::long_press` (0.5 seconds, as in UIKit and Flutter) opens context menus. With `Idiom::Desktop` this applies to touch screens, as Windows does; with `Idiom::Touch` to every press. A press that turned into a long press clicks nothing when it ends.
- With `Idiom::Touch` every control reacts within at least 44 by 44 points around its center, the default control size of iOS in Apple's guidelines.
- `Event::TouchDown` and `Input::touch` tell a press of a touch screen from a mouse button.
- `NavigationBar`, `LargeTitle`, `Toolbar` and `BarItem`, measured frame by frame on iOS 27 Mail recorded at 3x. The navigation bar has a round back button, 44 point glass buttons 16 points from the edges and 11 apart, and a title that blurs in once the large title scrolls under the bar buttons, its second line a few frames behind. A frosted scroll edge in the color of the content fades in over what scrolls beneath and ends in a straight line 10 points below the buttons. The toolbar lays out 48 point glass, 28 points from the sides and bottom, with a search field that takes the room left over.
- `Weight::Heavy`, used by large titles.
- `Theme::typography` and `Typography`: the fonts of large titles and bars. Sizes and places follow iOS 27, the weights are the app's choice. The defaults were measured on an iPhone with Bold Text on, so they are about one step heavier than iOS without it.
- `Painter::text_blurred` blurs only the text, in the shader, so text coming into focus leaves no blurred box over the content behind it.
- `Toolbar::search` makes the search field of a toolbar work: a click opens it, the other items fade out, the field stretches across the bar and takes the keyboard, and a round close button grows at the end, as in iOS 27 Mail. The close button or Escape closes it and clears the text. `BarResponse::searching` says when to show results. On a phone iOS also lifts the row above the keyboard; rust-glass targets desktops and the browser for now, so the field opens in place.
- `TextEdit::frameless` draws a field without its box, padding or focus ring, for text inside glass of your own, and `TextEdit::style` sets its font.
- `Toolbar::max_width` keeps a toolbar the width of a phone's in a wide window.
- The Inbox page fills the window like the Player; its Phone button shows it on a phone sized screen instead.
- `TextLayout::baseline`, the distance from the top of a layout to the baseline of its first line.
- `Painter::icon_with_stroke` draws an icon with thicker or thinner lines; `Icon::STROKE` is the regular width. Filled parts grow with the lines.
- `Icon::Mic`, `Icon::Filter` and `Icon::Compose`.
- `Material::edge_sides`: the dark line inside the outline follows the left and right edges, as iOS 27 draws buttons and bars, instead of fading on the side away from the light.
- An Inbox page in the showcase, and `--phone DIR` to render it as a 393 by 852 point phone screen at 3x, in light and dark. `--offsets FILE` replays a list of scroll positions frame by frame, to lay the result over a screen recording.
- `animation::Liquid` and `Flow`: glass that flows from one rectangle into another like a drop, fitted frame by frame to the menus of iOS 27. The outline and the volume move on separate springs, and the side that changes least takes what the volume leaves it, so a growing shape first swells into a round drop and then stretches out, and a shrinking one pulls in, bulges and drains with a small give. The point both rectangles share, such as the corner a menu shares with its button, stays put. `Context::flow` turns the bulges and overshoot off with `Theme::reduce_motion`.
- `popup_cover` tells a control drawn as a fill how much of it the glass of its popup covers.
- `--only a,b` in the showcase limits `--motion` to the clips named.
- `popup_from` and `PopupFrom` say what a popup grows out of. `PopupFrom::Glass` takes over the glass of the control that opened it: the popup starts with its shape, corners, material and press glow, turns into the menu, and flows back into the control when it closes, so there is only ever one piece of glass. `PopupFrom::Fill` fades in from a control drawn as a fill, and `PopupFrom::Point` grows from a point. `popup_shown` tells a control when to leave its glass to the popup.
- `Corner::Exact` gives corner radii and the exponent of the curve directly, and `Corner::blend` turns one kind of corner into another without a jump.
- `--motion` in the showcase also renders the slider and the tab bar thrown into each end, a menu, the color well and the context menu, frame by frame.
- The trace written with `RUST_GLASS_TRACE` shows the quality step of each frame.
- `--preview` in the showcase also renders a menu that grows out of its button and flows back, for the README.

### Changed
- The preview pictures and clips show the components of v0.5, and the roadmap has its release date.
- The Linux job of the development branch runs its tests one at a time.
- The test that draws every widget with extreme numbers allows 20 seconds per page, for slow CI runners.
- Dark segmented controls are clear as on iOS 27: the page or the glass shows through the track and the thumb, and the held thumb turns into a lens with no gray in it. The light ones are the same as before.
- The empty part of sliders and progress bars on dark content is fainter, as in iOS 27 Settings. `Surface::track_color` returns it.
- `--capture` in the showcase also renders the Sliders and Segments pages in the dark appearance.
- `Cargo.lock` moves from withdrawn versions of `serde`, `pin-project-lite` and `owned_ttf_parser` to current ones, with the `ab_glyph` that goes with them.
- Changes far apart are drawn again in up to four areas instead of one rectangle around all of them. The picture is the same, pixel for pixel. Two small things that move in opposite corners take 0.3 ms instead of 3.2 ms on Intel UHD.
- The README features Glass Studio, with pictures of its components, their code and the studio page.
- One motion system for every control: switches, sliders and the hue bar share their thumb springs, and alerts, windows and toasts share the springs they open and close with.
- Button groups, steppers and bar groups light and swell as one piece of glass under a press, and split buttons, checkboxes, radio buttons and color wells answer a press the way buttons do.
- The hue bar of the color picker is a slider: its thumb lifts and stretches, gives at the ends, and takes the arrow keys and screen readers.
- A short flick down closes a sheet, a flick up keeps it open, and a slow pull still closes it past a quarter of its height.
- The buttons of a minimized tab bar swell and light up under a press, and take the keyboard focus and screen readers.
- The press light of a tab bar fades as fast as that of other glass, as measured on iOS 27 Weather.
- The studio page for materials and themes moved from the showcase to Glass Studio. The wallpapers, the headless renders and the frame budget of both apps are in `examples/support`.
- Light glass over white is as bright as on iOS 27 Phone, with the soft shade inside its edge and the faint shadow below it. `Material::inner_shadow` sets the shade, and a gentle `Material::range_slope` gives bright content the contrast.
- The held tab selection has the inner shade and the drop shadow of iOS 27, and tab icons have the size and weight of the App Store.
- A thrown wheel slows down like a scroll view of iOS and clicks onto its row. Let go between two rows, it is drawn to the nearest one at once.
- `Spinner` turns in steps with the shades of iOS 27.
- A press lights glass like an exposure, as on iOS 27: colors behind it get brighter and richer instead of milky, up to 2.7 times at the pointer, and less on wide glass. It fades out a little faster.
- Check marks lead the rows of a menu, separators in menus start at the labels, and check marks and chevrons are bolder, as on iOS 27.
- Breaking: glass is light or dark with the theme over any backdrop, as on iOS 27. `Theme::adaptive`, which switches small glass with what is behind it, is an option and off by default. `Glass::darkness` is an `Option`, and `None` follows `Theme::dark`, so glass an app draws itself is dark in a dark theme.
- The edge of glass follows iOS 27 more closely, in light and dark: the thin dark line runs around the glass instead of inside it, and the light inside it keeps the color of the glass. Held thumbs are 1.2 points smaller, so their edge stays where it was.
- `Material::THICK` for menus, sheets, dialogs and windows has the same edge as buttons and bars, and a softer shadow, measured on iOS 27 Maps, Safari and Photos.
- The menu of a bar group melts into the group as on iOS 27 Calendar: it shrinks into a drop under the item that opened it while the glass of the group wells up out of it, both in one outline, and the other way round as it opens.
- The held thumb of sliders and switches matches iOS 27: neutral edges, a soft shade under the top edge and a hollow shadow. Slider thumbs lift to 59 by 38 points over a 6 point track.
- Light glass takes on more of the color behind it, and tinted light glass is less white over dark content. Both match iOS 27 recordings of Maps and Settings.
- Breaking: `Material::range_slope`, how fast the brightness of glass follows its backdrop in the light and the dark appearance. A slope of 0 fills the range evenly, as `light_range` and `dark_range` did before.
- Regular and thick glass show the colors iOS 27 shows, measured on 13 colors behind its bars and menus: brightness is remapped along a soft curve and color passes through at full strength, so dark glass follows what is behind it. A test pins the measured colors. `Material::saturation` scales the color that passes through, with 1 as full strength.
- The edge of regular glass follows iOS 27: a bright line right on the outline, equal at the top and bottom, and a thin darker line on the sides. The held blob of a tab bar has that side line too, in light and dark.
- The upper half of the `Theme::glass_tint` slider compresses highlights and color, and the lower half changes only the blur, as the transparency setting of iOS 27 does.
- Breaking: `Options::min_size` is an `Option`, `None` by default, which takes the minimum size from the content. `Some((width, height))` sets a fixed minimum as before.
- `Ui::allocate` counts only the height of a widget towards the minimum of its layout, so a widget that fills the width it is offered never holds the window at its size.
- The showcase opens on the Ribbons wallpaper and takes its minimum window size from its pages. Four photo wallpapers from Unsplash join the drawn ones: Violet, Pastel, Lenses and Prism, at 3840 by 2160, credited in `examples/support/wallpapers/CREDITS.md`. `--capture` renders Glass Studio on each of them.
- Shapes of one glass element blend only where their outlines face each other, with the orientation weighted smooth union recovered from Apple's renderer: the blend is full across the gap between two shapes and falls to none where their outlines face the same way. Two shapes are bridged by a narrow neck instead of swelling towards each other, and shapes that lie over each other keep their outline without a crease. This changes the look of `Glass::group`, the split button and toasts.
- Breaking: `TextStyle` has a new field, `truncate`, so a struct literal without `..` needs it.
- Breaking: `Glass::shapes` is a `GlassShapes`, which keeps up to two shapes inline, so most glass paints without a heap allocation (about 2 to 4 percent fewer allocations per frame on every page). `Glass::group` takes a `Vec`, an array or a `GlassShapes`.
- `sheet` moved to `widgets::sheet`; `widgets::dialog::sheet` still works.
- Breaking: `Platform::button_order` is no longer `const`. On Linux it follows the desktop the app runs in: the primary button comes first in a KDE Plasma session, as in Qt's `KdeLayout`, and last elsewhere, as in the GNOME guidelines. The desktop comes from `XDG_CURRENT_DESKTOP` and `KDE_FULL_SESSION`.
- The controls at the end of a `SettingsRow` sit at its end and are offered all the room the title leaves; when they do not fit beside the title they go under it, as rows do on iOS at large text sizes.
- Layout offers each widget the width of its row or column and the widget takes what it needs within it, as in SwiftUI: `Ui::allocate` gives at most that width, buttons end a label that does not fit in an ellipsis, and segmented controls share what they get among their segments. Text in a row wraps at the width of the row, or ends in an ellipsis in a row of a fixed height.
- A row made with `Ui::horizontal` goes on in a new line when the next widget does not fit, instead of running past the edge of its container. Rows in a fixed rectangle stay on one line.
- Cards, glass panels and `Panel` clip what does not fit inside them.
- `NavigationBar` and `Toolbar` put items that do not fit into an overflow menu behind a round button, and the toolbar search field becomes a round search button when it has no room for its hint. The navigation bar title ends in an ellipsis before the trailing items.
- The showcase keeps its window at least 720 by 520 points, the sidebar and a page as wide as a phone. Its sidebar scrolls the pages above the footer, the Player and Selection tab bars fit their sheet and card, and Inbox senders end in an ellipsis before the time.
- The renderer grows its buffers for adaptive glass and for levels of glass over glass as a page needs them, so every adaptive element is measured however many a page has. Past 254 levels of glass over glass the top ones share a pass, and the renderer logs a warning the first time.
- A `GlassContainer` keeps its working lists from frame to frame: the Buttons page makes about 13 fewer allocations per frame. `Context::take` leaves the default in place of the state it moves out, so putting it back with `Context::set` costs no allocation.
- A `Spring` at rest on its target returns at once from `Spring::step`.
- The README lists the features of rust-glass as plain points and has a section on speed again. How the glass is drawn moved to the guide.
- The frame budget measures a time against the slowest run of the commit before, so a runner whose speed drifts between two runs of the same build no longer fails a push. Counts still have to match.
- The Lists & Drag page of the showcase builds its labels in one buffer: about 310 allocations per frame instead of about 960.
- Breaking: `alert` lays out its buttons in `Theme::button_order`. On Windows the primary button comes first, as in WinUI dialogs; on macOS and Linux it stays last, as in Apple's and GNOME's guidelines. The returned index still points into the list passed in, which runs from the cancel button to the primary one.
- Breaking: `Event` has a new variant, `Event::TouchDown`, and `Theme` new fields, so a struct literal without `..` needs them.
- Breaking: `PopupFrom` and `BarItem` have new variants, `PopupFrom::Source` and `BarItem::Spacer`, so a `match` on them needs arms for them.
- A double click allows the same 6 points of movement as the start of a drag.
- Breaking: `Material::REGULAR` takes the look of iOS 27 bars and buttons, measured on screen recordings at 3x: no drop shadow, a crisp dark line along the outline that is darkest on the left and right edges (about a third as dark at the top and bottom, and kept over the rim on light glass), no shade under the top edge, and lighter dark glass (from 0.06 to 0.17 over black). `Material` has a new field, `edge_sides`, so a struct literal without `..` needs it. `CLEAR` and `THICK` keep their edges and shadows until they are checked against footage.
- Breaking: `Weight` has a new variant, `Weight::Heavy`.
- The README opens with the brand header, badges for crates.io, docs.rs, the license and the tests, links to the guide, API docs, roadmap and changelog, and a short section on what rust-glass does differently. The preview pictures and clips are rendered again from the current showcase.
- Thumbs and the tab bar blob change shape with their change of speed instead of their signed acceleration, so the shape is the mirror image whichever way they travel. Speeding up stretches them along their path, and a stop squeezes them narrow and tall as if they ran into a wall, at the left end as at the right. Before, a stop at the left end made them wide and flat.
- The filled part of a slider is empty with the thumb at the start and reaches the end of the track with the thumb at the end. It used to stop at the center of the thumb, short of both ends. Its start stays round as it grows from nothing.
- Every popup flows on `Liquid`. The glass of the control pinches into a small round drop, a little smaller than its short side and moved a little towards the menu, as in the iOS 27 footage. The drop swells round and stretches into the menu, and the menu rounds up, bulges and drains back into the control. While it flows the glass is a capsule, with round ends and straight sides, and it takes on its corners as it settles, so a long control such as the color well no longer turns into a wide oval. Before, the shape grew like a rectangle scaled from its corner. It now measures its content in the frame it opens, so it never turns towards a new shape halfway.
- A menu button or combo box on a glass card lifts its fill into the glass of its menu and takes it back as the menu lands, instead of fading the menu in over it.
- A context menu grows at the pointer from a small round drop.
- A `Liquid` shape that grows never gets wider than it is long on the way, unless it starts or ends that way. A menu about as tall as it is wide grows out of its drop as a circle; before, the volume ran ahead of the outline and it shot out into an oval almost three times as wide as tall.
- A press outside an open popup with the secondary button closes it too.
- Breaking: `context_menu`, `popup` and `popup_from` take the content as `FnMut` instead of `FnOnce`.
- The fill of a slider ends under the middle of the thumb, as on iOS, and only near the ends, once the edge of the lifted thumb passes the end of the track, does it ease to that end of the track. The track is 7 points shorter at each end, so the thumb runs past it as on iOS.
- A menu button, combo box and color well turn into their menu: the menu starts as the glass of the control, with its corners, and the color well's picker starts in its color. When the menu closes, its content blurs out, the glass flows back into the control with a small give, and the control's label comes back sharp on top of it. Before, the menu faded in over the control and the label snapped from blurred to sharp at the end.
- The content of a popup and of a window stays inside their rounded glass while they grow and shrink. It was cut by a plain rectangle, so for a few frames square corners of the content, such as the color pad of the picker, showed past the rounded glass.
- `Quality::Auto` leaves out the first 15 timed frames after the window was idle, while the GPU clocks up, and steps down after six slow frames in a row instead of three. Before, nearly every animation that started from rest stepped down partway through, which took away shadows, rainbow edges and the smooth blur filter for two seconds and changed the look of every edge during the motion.
- Breaking: `Corner` has new variants, `Corner::Exact` and `Corner::Each`, so a `match` on it needs arms for them.

### Fixed
- Text cut off with an ellipsis stays within its width. It could be up to a pixel wider.
- A sheet caught while it rises stays under the finger. It jumped to its full height.
- The color picker keeps the saturation of a color that is dragged to black.
- A tab picked while the tab bar is minimized is already selected when the bar expands. The same holds for every control and animated value that changes while it is out of sight.
- Thumbs of sliders, segmented controls and tab bars stay in place when the control changes its width.
- A switch dragged to the other side and back keeps its value.
- A wheel or a list held still before the release stays where it is, and the speed of a throw is the same at every refresh rate.
- A row with a spacer goes back to one line when its content fits again. It stayed on two lines once it had wrapped.
- A label keeps its last letters on screens between whole scales, such as 150 percent. It could end in an ellipsis inside a widget made to fit it.
- Rows with `SwipeActions` keep the spacing of their layout.
- A menu that was open when the app showed another page is closed when its page comes back.
- The outline of glass keeps a whole pixel on screens below 200 percent, so a light tab bar stays visible over white while its selection is held.
- Text that moves slowly up or down no longer shakes by a pixel, as at the end of a thrown wheel.
- The rows of a context menu with a preview and the content of a sheet come in smoothly. They stayed at 40 percent until the motion ended and then jumped to full strength.
- The window behind a context menu with a preview stays sharp and dims less in the light appearance, as measured on iOS 27 Photos.
- The keyboard stays inside an open alert, sheet or context menu with a preview, and focus returns to the control that opened it. Tab, Enter and Space reached the controls behind it.
- Content pulled past the end of a scroll area returns at the same speed at any refresh rate; it came back about three times as fast at 240 Hz as at 60. The press glow and the throw of a dropped item follow time in the same way.
- A tooltip draws no frames while it waits to appear.
- The overflow menu of a bar takes over the glass of its button, which was drawn under it as well.
- Text is laid out again when `TextEngine::sans` or `TextEngine::mono` changes.
- A glyph larger than the whole atlas is left out; it emptied the atlas in every frame and kept the window drawing.
- Closed popups are forgotten, so popups with ids made at run time take no memory after they close.
- The bend of glass runs out smoothly in the middle of a neck between two merging shapes, where a fine swirl showed at strong refraction: the blended distance is corrected by its slope.
- Wide rainbows at the edge of glass take up to 64 steps instead of 8, one for every pixel and a half they spread over, so strong dispersion over sharp edges is smooth. Narrow ones cost the same as before.
- A sheet `within` an area dims only that area. The dimming reached 64 points past it, over a sidebar next to it.
- The target of a context menu with a preview no longer disappears for one frame when the menu closes.
- A frame drawn in part matches the same frame drawn in full on every page. Each level of the blur chain fills only the texels whose filter stays inside the capture, so glass next to a change no longer picks up the last frame from past the edge of the redrawn area (1 to 2 steps of 8 bit color on the Segments & Tabs and Windows & Sheets pages). It costs nothing: the same pixels are captured.
- Clear glass with a lens captures as far and as many blur levels as its rim reads. The rim blurs by up to 6 pixels more where the lens bends steeply, and glass with `Material::magnify` under 1 reads past its body; neither was counted, so the rim of the tab bar lens could read blur levels left from an earlier frame.
- Equal items in `Ui::reorder` get ids of their own, numbered by their order among each other, so they no longer share state.
- A control in a `SettingsRow` that sizes itself to the room it gets, such as a segmented control with a width, takes its full width from the first frame instead of staying squeezed.
- The title of a navigation bar no longer leaves blurred boxes over the list while it comes in or leaves. It blurred everything behind it in a rectangle; now only the letters are blurred.
- A popup no longer leaves the control without glass for a frame when it hands the glass back.
- A right click elsewhere on the target of an open context menu no longer moves the open menu there in one jump. The open menu closes where it is and a new one grows at the new place.

## [0.4.0] - 2026-11-28

### Added
- `Quality` and `Context::quality` set how far glass may be simplified to keep up. Windows start at `Quality::Auto`: after three large frames over 14 ms of GPU time the glass steps down, and it steps back up after 120 frames with plenty of room. `Reduced` drops glass shadows, so glass covers only its body; at 4K on Intel UHD Graphics that makes a page 12 percent faster and opening a menu or a sheet about a fifth faster. `Low` also drops rainbow edges, light spilled onto edges and the bicubic blur filter. `FrameStats::quality` is the step a frame was drawn with. `Headless` draws at `Quality::Full`.
- `Headless::set_half_resolution` and `RUST_GLASS_NO_HALF=1` draw large blurred glass at full size everywhere, for comparison.
- The showcase takes `--quality full|reduced|low` for its headless renders, its Material Lab shows the quality step when it is not full, and the frame budget counts the heap allocations of a frame drawn in full.
- Only the part of the window that changed is drawn again. Each frame is compared with the last on a grid of tiles, and glass keeps the backdrop it captured while nothing under it changed. A still page now costs about 0.4 ms of GPU time instead of 3.5 to 5 ms at 1770 x 1170, and the Feedback page with its spinner 1.5 ms instead of 3.8. `RUST_GLASS_FULL_REDRAW=1` turns it off. Partial frames match full redraws pixel for pixel in every page and gesture of the capture run.
- `Context::request_repaint_after` asks for a frame later and lets the window sleep until then. `Context::waker` returns a `Waker` that wakes the window from another thread.
- `Context::hidden` and `Ui::hidden` run UI code without showing it: text is shaped and state kept, but nothing is painted, reacts, takes focus or asks for frames. Use it to prepare a page before it is shown.
- `Sense::Press` clicks when the button goes down. `nav_list` selects with it, like a sidebar on macOS, and runs the frame again so content drawn before the list shows the new page at once.
- `FrameInfo::last` and `FrameInfo::peak` give the last frame unsmoothed and the slowest of the last two seconds. `FrameStats` has `gpu_ms_last` and `redrawn_px`.
- `RUST_GLASS_TRACE=file` writes every frame with its timings and the time from input to the frame on screen.
- `ScrollArea::content_width` centers a narrower column in a vertical area and keeps the bar at the edge. `ScrollArea::bar_inset` moves the bar.
- `Ui::with_max_width` centers a column of at most a given width. `Ui::scroll_wheel` registers a scroll area cut to the clip.
- `Context::set_retention` and `TextEngine::set_retention` set how long unused state and text stay cached.
- `Material::liquidity` sets how liquid glass feels in motion: how far thumbs and the tab bar blob stretch and how long they wobble. The Material Lab has a slider for it.
- Pressed glass lights up where the pointer touches it, spreading through the body and catching the rim nearby, as on iOS 27: `Glass::glow`, set by `PressEffect::apply` for buttons, toolbars, menus, steppers, checkboxes, color wells and the tab bar.
- `Ui::drag_source_id` takes an id as it is, so an item keeps its state when it moves from one list to another.
- `--motion DIR` in the showcase renders drops, presses and the album view frame by frame, and the `reference` tool takes `store` to replay a tab bar at the scale of the iOS 27 clips.
- Window options: `Options::visible`, `Options::icon`, `Options::title_bar_follows_theme`, `Options::title_bar_colors`. `Context::hide_window` and `Context::show_window`. `App::close_requested` and `App::window_created`, and `winit` is re-exported.
- `Spring::step_within`, `Spring2d::step_within` and `SpringRect::step_within` stop a spring once the rest of its motion stays within a precision in the units of the value. `Spring::PRECISION` is what `step` uses.
- `Headless::set_full_redraw` draws every frame in full, to time the whole window.
- A frame budget for the showcase: `--bench FILE` times every page drawn in full and counts the passes, captured pixels and frames until rest of nine interactions, and `--compare BASE HEAD` fails when HEAD is more than 15 percent worse. Each push to dev is compared with the commit before it on the macOS runner.

### Changed
- The inside of large blurred glass, such as sidebars, sheets and pages that blur as they appear, is shaded at half resolution and scaled up; the edge, where glass bends and catches the light, stays at full size. The picture is the same within one step of 8 bit color. At 4K on Intel UHD Graphics pages draw about 4 percent faster and the album and sheet transitions 5 to 11 percent.
- Breaking: `FrameStats` has a new field, `quality`, so it can only be built with `..Default::default()`.
- A frame allocates about a quarter less: the renderer keeps its lists from frame to frame, and widget state stored again for the same id is overwritten in place. A showcase page drawn in full now allocates about 330 times instead of about 450, nearly all of it inside wgpu.
- Springs stop once the rest of their motion stays within half a step of an 8 bit color, or a hundredth of a point for positions, instead of waiting for their speed to die out. Windows go idle sooner: a switch draws 61 frames after a click instead of 153, a tab bar tap 50 instead of 78, and buttons, menus, sheets, page changes and the album view 2 to 12 percent fewer.
- Glass blurred by more than about 3.3 pixels no longer copies the sharp scene before it reads it: the first level of its blur is filtered from the scene directly, since the shader never reads the sharp level for it. That covers panels, sheets and toolbars of the regular material. Captured pixels drop by about 70 percent on eight of the eleven showcase pages, and a page drawn in full takes about 5 percent less GPU time (Player 5.4 to 4.4 ms on Intel UHD Graphics at 1770 x 1170). The pictures are the same.
- The tab bar blob, refitted to iOS 27 footage in light and dark: with a wide refracting edge that pulls the content around it into a rainbow, no outline, a stretch as it lands and no wobble after. Held, it is 112 by 77 points, overhangs the bar by 7.5 points, stretches less and follows the pointer without overshooting the ends of the bar. It settles in under 0.4 s after a stop instead of about 1 s, and drops back into the selection faster after a tap.
- The selection of the tab bar at rest is a flat shade of the bar as on iOS 27: a little darker on light glass and much darker on dark glass, where it used to be lighter.
- The edge of glass reads as the surface curving away instead of a drawn line: the rim fades softly into the body, and a band along the edge turns slightly darker on light glass. On dark glass the band no longer lightens, and the soft part of the rim and the light spilled onto the edge are halved, so menus, sidebars and panels keep a fine rim without a glow along their edges.
- A dropped item flies on from where it was let go with the speed it had, stays lifted until it is over its place, then sets down. Its place stays empty until it lands, so the item is never seen twice or in place early.
- Widget state and the adaptive state of glass are dropped only after 1200 frames and five minutes without use, and shaped text after 240 frames and 30 seconds. Before, a window that drew all the time lost them within seconds, so a page you came back to paid its first frame again and lost its scroll position.
- Glass far apart is captured in separate rectangles instead of one that covers both, which halves the copied area on some pages.
- The glyph atlas grows to 4096 pixels before it is emptied, so a long animation of scaled text no longer re-rasterizes every visible glyph in one frame.
- A focused text field, a toast at rest and scroll bars waiting to fade no longer draw every frame. They ask for the frame they need.
- Text and icons wholly outside the clip are skipped before their glyphs are rasterized.
- `Headless::settle` also waits for frames asked for with `request_repaint_after`.

### Fixed
- A new line in a multi-line text field put the caret two lines down until the next character was typed: the empty last line was laid out twice.
- The selection of a segmented control at rest sat a pixel low at some display scales, leaving a hair of the track above it. Its inset is now a whole number of pixels, the same above and below.
- A click that changes what is shown without starting an animation is drawn at once. The window used to wait for the next input, so the album view of the showcase opened only when the pointer moved.
- A card dropped in the other list of the showcase lands from where it was let go instead of appearing in place.
- A scroll area shorter than its scroll bar no longer panics.
- Widgets inside hidden content no longer join the Tab order.

## [0.3.0] - 2026-11-26

### Added
- `Gauge::thickness`, `Gauge::label_size` and `Gauge::label_padding`. The label of a gauge shrinks until it fits inside the ring with the padding to spare, so a word like "Battery" no longer touches it.
- `ProgressBar::track` sets the color of the unfilled part.
- Drag sources lift onto their glass plate as soon as they are pressed, follow the pointer into the drag without a jump, and settle back into place when let go.
- `Vec2::abs`.
- Pages of the showcase come into focus as they appear, using `Painter::blur`.
- `Context::morph` moves an element from the view that showed it to the view that shows it now. In the showcase, album covers grow from the grid into a detail view and back.
- Scroll areas scroll to show a widget that gets focus from the keyboard or a screen reader.
- The items of a reorderable list move apart to make room for the dragged item, where a line used to mark the spot.
- `Painter::blur` blurs what is already painted in a rectangle, and `Material::blur` is the glass behind it.
- Menus, popups, alerts and sheets bring their content into focus as they form, instead of only fading it in.
- A mask added while another is active is combined with it. A segmented control or tab bar inside a scroll area now fades at its edge like everything else.
- `Context::remove_image` frees an image.
- API docs for every public item. Pushes to dev fail when the docs have warnings.

### Fixed
- A collapsing section no longer stalls one spacing short of closed and then jumps shut. Opening starts without a jump too.
- Menus, combo boxes and context menus fade out together with their shape. The glass no longer lingers over the button at a third of its strength and vanishes at the end, and a context menu no longer leaves a dot behind.
- The blur that brings popups, alerts and sheets into focus fades with them, instead of outlasting them and disappearing at once.
- Button labels no longer shake when a press is released. The release settles without a wobble, labels never shrink below their size at rest, and scaled text lands on the same pixel it rests on.
- An element that morphs between views follows its target when the target moves, settles as soon as it is in place, and the album cover's shadow sinks back as it lands.

### Changed
- The guide describes how drag sources lift on press and how a morph follows a target that moves. The README lists morphs and content blur, and points to the planned egui integration.
- The progress bar is a flat capsule in one color, 6 points high, without a gradient or gloss.
- The album view of the showcase opens faster, and morphs travel on slightly quicker springs.
- New preview pictures and clips of the rebuilt showcase, including the album view and the Lists page. The preview run writes the crop of each clip next to its frames.
- Breaking: each widget has its own module, such as `widgets::menu`, `widgets::dialog` and `widgets::toggle`. The old `bars`, `controls`, `overlay`, `gel` and `dnd` modules are gone. The prelude still exports every widget.
- Breaking: `Checkbox`, `Radio`, `ProgressBar`, `Gauge`, `Spinner`, `Image`, `Collapsing`, `ColorPicker`, `Stepper`, `SplitButton`, `TabBar` and `ComboBox` are created with `new` and builder methods instead of struct literals. `Row` is now `SettingsRow`.
- Breaking: renamed modules `anim` to `animation`, `geom` to `geometry`, `access` to `accessibility` and `icons` to `icon`.
- Breaking: renamed `Spring::x` and `Spring::v` to `value` and `velocity`, `Spring::at` to `Spring::new`, `Spring2` to `Spring2d`, `Context::animate2` to `animate_vec2` and `Context::tune` to `tuning`.
- Breaking: renamed `Context::ppp` to `pixels_per_point`, `Context::host` to `host_commands`, `HostCmd` to `HostCommand`, `Context::copy` to `copy_text`, `Context::adapt` to `backdrop` and its result `Adapted` to `Backdrop`.
- Breaking: renamed `Ui::max` to `max_rect`, `Ui::alloc` to `allocate`, `Ui::alloc_interact` to `allocate_response`, `Ui::text_with` to `styled_text` and `Response::tip` to `on_hover_text`.
- Breaking: renamed `Theme::frost` to `glass_tint`, `Material::frosts` to `glass_tint_response`, `Material::chroma` to `dispersion`, `Material::bleed` to `light_spill`, `Glass::lit` to `brightness`, `Corner::Round` to `Corner::Circular` and `Tuning::GEL` to `Tuning::PRESS`. The `knob` and `track` color setters of sliders and segmented controls are now `thumb_color` and `track_color`.
- Breaking: the colors of `Surface` end in `_color` (`text_color`, `secondary_color`, `fill_color`, `strong_fill_color` and so on), and `Surface::dark` is `darkness`. `Theme::text` and `Theme::background` are `text_color` and `background_color`.
- Breaking: renamed `Theme::body`, `caption` and `title` to `body_size`, `caption_size` and `title_size`, and `Theme::high_contrast` to `increase_contrast`.
- Breaking: renamed `Context::clear` to `clear_color`, `Context::ime` to `ime_area`, `Input::secondary` to `secondary_clicked`, `Input::double` to `double_clicked`, `Cursor::ResizeH` to `ResizeHorizontal` and `PressEffect::press` to `amount`.
- Breaking: `FrameStats::gpu_ms` is an `Option`. It is `None` where the GPU cannot measure time, such as the virtual machines of the macOS runners.
- Parameters of public functions have full names, such as `rect` and `color` instead of `r` and `c`.
- Shorter README and roadmap. The guide uses the new names and says which screen readers have been tried. Its examples compile again after the renames.
- Breaking: `Panel::flips` is now `Panel::adaptive`.
- `section` draws its title inside the card, so it stays readable over any wallpaper. Cards are a little more opaque.
- The showcase puts every group of widgets on a card with a title and a one line explanation, labels every control, and draws page titles on a soft shade. Debug timings moved from the sidebar to the Material Lab, and the Reference page left the showcase (the `reference` binary still replays the reference gestures).
- Breaking: the renderer, draw lists and glyph atlas are no longer public. `Context::center` is removed, use `ctx.screen.center()`.

## [0.2.0] - 2026-11-26

### Added
- Accessibility through AccessKit. Screen readers see every built in widget with its role, name, value and state, and can press buttons, flip switches, move sliders and steppers, pick tabs and segments and set the text of fields. The tree is built only while a screen reader listens. `Ui::access` describes your own widgets and `Context::access_label` names controls without text.
- Rows of a settings list give their title to the switch, slider or stepper at their end.
- Horizontal scrolling with `ScrollArea::horizontal()` and scrolling on both axes with `ScrollArea::both()`. The wheel goes to the innermost area that scrolls on its axis, so a row of cards inside a page leaves vertical scrolling to the page. Shift turns the wheel sideways.
- `ScrollArea::show_rows` lays out only the visible rows of a long list. A hundred thousand rows cost as much as ten.
- `ScrollArea::fade_sides`, `width`, `content_width`, and `scroll_offset` and `set_scroll_offset` to save and restore a position.
- Drag and drop: `Ui::drag_source` lifts its content onto a glass plate that follows the pointer, `Ui::drop_zone` accepts payloads of one type and lights up under them, `Ui::reorder` reorders a list by dragging. Escape cancels a drag.
- Undo and redo in text fields with Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y (Command on macOS). Typing undoes a word at a time.
- Input method composition shows underlined at the caret, and the candidate window opens next to it.
- `Ui::scope` and `Ui::scope_id` lay out a group of widgets as one, `Ui::reserve` sets a minimum size.
- Lists & Drag page in the showcase.
- Tests and headless renders on macOS and Linux for every push to dev.

### Changed
- The input method is enabled only while a text field has focus.
- `Context::scroll_area` routes wheel input per axis. `Context::scroll_area_axes` takes the axes an area scrolls on.

## [0.1.1] - 2026-11-25

### Changed
- Development moved to the dev branch. Merging it into main makes a release.

## [0.1.0] - 2026-11-25

First public release.

### Added
- Guide on how to build an app, also part of the API docs. Its examples are compiled by the tests.
- License: MIT or Apache-2.0, at your option.
- Published on crates.io. Later versions are released from pushes to main.
- Glass material with refraction, dispersion, variable blur, adaptive tint, rim light, inner glow and color carrying shadow. Presets: regular, clear, thick, lens.
- Renderer on wgpu where glass refracts everything drawn below it, including other glass.
- Immediate mode layout, input routing with layers, keyboard focus and spring animation.
- Components: buttons, slider, switch, segmented control, tab bar, text fields, menus, pickers, progress, toasts, alerts, sheets, windows, scroll area and more.
- Settings for frost, light and dark, reduced transparency, reduced motion and increased contrast.
- Showcase app with a live material editor, and headless capture with timings.
- Preview folder with pictures and three clips (tab bar, slider, + button), rendered with `--preview`.
- Tab bar selection lifts into a clear blob that stands proud of the bar, with rainbow caps. It gets milkier towards the tinted end of the transparency setting.
- Windows open centered and fit the monitor.
- Image mipmaps, so scaled down pictures stay smooth.

### Changed
- The light spot under the pointer is gone and the virtual light no longer follows the mouse. A press only brightens the surface evenly and slightly.
- Edges, rims and masks use a wider anti-aliasing profile, the strongly bent zone at the rim is supersampled, and resting controls sit on whole pixels.
- Thumbs change shape with acceleration instead of speed, fitted to the reference footage. Slider, switch and segment thumbs keep their area.
- The default transparency sits between ultra clear and tinted.
- Showcase pages form with a short transition.
- The tab bar blob is wider and flatter (104 by 72.4 points), squeezes as a whole with squarer shoulders, and follows a softer spring. Size, outline and motion are fitted to the reference clip.
- The caps of the blob taper along its corners and carry rainbows only there. The labels under it bend in a pass of their own.

### Fixed
- Sliders, switches and segmented controls stay in place while their window is dragged.
- The drops of a split button separate completely once open.
- Menus stay attached to a button that scrolls or moves.
- Springs no longer jump the last fraction of a point when they settle.

[Unreleased]: https://github.com/MasterKPG/rust-glass/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/MasterKPG/rust-glass/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/MasterKPG/rust-glass/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/MasterKPG/rust-glass/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/MasterKPG/rust-glass/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/MasterKPG/rust-glass/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/MasterKPG/rust-glass/releases/tag/v0.1.0
