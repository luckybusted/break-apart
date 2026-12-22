//! The game's icon in the Dock and the app switcher (Cmd+Tab).
//!
//! macroquad can set an icon, too, but only one of 64 x 64 pixels, which the
//! Dock blurs. So we give macOS the full picture ourselves.

/// Shows our icon while the game runs.
#[cfg(target_os = "macos")]
pub fn show_in_dock() {
    use macroquad::miniquad::native::apple::frameworks::*;

    // Built into the program, like the logo.
    let png = include_bytes!("../assets/break-apart-icon-1024.png");
    // Icons on macOS have an empty margin around them. Without it, ours
    // would look bigger than its neighbors.
    const SIZE: f64 = 1024.0;
    const MARGIN: f64 = 96.0;
    let rect = |margin: f64| NSRect {
        origin: NSPoint {
            x: margin,
            y: margin,
        },
        size: NSSize {
            width: SIZE - 2.0 * margin,
            height: SIZE - 2.0 * margin,
        },
    };

    // `msg_send!` calls a method of macOS's own (Objective-C) classes. The
    // compiler can't check those calls, so they must be marked `unsafe`: we
    // promise that they're right.
    unsafe {
        // `ObjcId` = a reference to any Objective-C object.
        let data: ObjcId =
            msg_send![class!(NSData), dataWithBytes: png.as_ptr() length: png.len() as u64];
        let picture: ObjcId = msg_send![class!(NSImage), alloc];
        let picture: ObjcId = msg_send![picture, initWithData: data];
        if picture.is_null() {
            return; // not a readable picture: keep the default icon
        }
        // Draw it onto an empty picture, a bit smaller.
        let icon: ObjcId = msg_send![class!(NSImage), alloc];
        let icon: ObjcId = msg_send![icon, initWithSize: rect(0.0).size];
        let () = msg_send![icon, lockFocus];
        let () = msg_send![picture, drawInRect: rect(MARGIN)];
        let () = msg_send![icon, unlockFocus];

        let app: ObjcId = msg_send![class!(NSApplication), sharedApplication];
        let () = msg_send![app, setApplicationIconImage: icon];
    }
}

/// Other systems: nothing to do (the game is made for macOS).
#[cfg(not(target_os = "macos"))]
pub fn show_in_dock() {}
