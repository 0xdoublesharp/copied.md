//! Explicit user actions only. Read AXSelectedText directly and invoke the
//! destination's standard Paste menu item. Never synthesize typing or Return.
use objc2_app_kit::NSWorkspace;
use objc2_foundation::NSString;
use std::{
    ffi::c_void,
    ptr,
    time::{Duration, Instant},
};

type Ref = *const c_void;
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> Ref;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementCopyAttributeValue(element: Ref, attribute: Ref, value: *mut Ref) -> i32;
    fn AXUIElementSetMessagingTimeout(element: Ref, timeout: f32) -> i32;
    fn AXUIElementPerformAction(element: Ref, action: Ref) -> i32;
    fn AXUIElementIsAttributeSettable(element: Ref, attribute: Ref, flag: *mut u8) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFGetTypeID(value: Ref) -> usize;
    fn CFRelease(value: Ref);
    fn CFRetain(value: Ref) -> Ref;
    fn CFEqual(a: Ref, b: Ref) -> u8;
    fn CFStringGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(value: Ref, kind: isize, result: *mut i32) -> u8;
    fn CFArrayGetTypeID() -> usize;
    fn CFArrayGetCount(value: Ref) -> isize;
    fn CFArrayGetValueAtIndex(value: Ref, index: isize) -> Ref;
    static kCFBooleanTrue: Ref;
}

// Each instance owns exactly one non-null Create/Copy/Retain reference.
struct Value(Ref);

impl Drop for Value {
    fn drop(&mut self) {
        // SAFETY: ownership is unique and the pointer has not been released.
        unsafe { CFRelease(self.0) }
    }
}

impl Value {
    fn attribute(&self, name: &str) -> Option<Self> {
        let key = NSString::from_str(name);
        let mut result: Ref = ptr::null();
        // SAFETY: AX element type checked, NSString bridges to CFString, result is an out pointer.
        unsafe {
            if CFGetTypeID(self.0) != AXUIElementGetTypeID()
                || AXUIElementCopyAttributeValue(self.0, ptr::from_ref(&*key).cast(), &mut result)
                    != 0
                || result.is_null()
            {
                return None;
            }
        }
        Some(Self(result))
    }

    fn text(&self, name: &str) -> Option<String> {
        let result = self.attribute(name)?;
        // SAFETY: CFStrings are toll-free bridged to NSString and result is live through the copy.
        unsafe {
            (CFGetTypeID(result.0) == CFStringGetTypeID())
                .then(|| (&*result.0.cast::<NSString>()).to_string())
        }
    }

    fn children(&self, max: isize) -> Vec<Self> {
        let Some(array) = self.attribute("AXChildren") else {
            return Vec::new();
        };
        // SAFETY: only read in-bounds array elements and retain each AX element before dropping the array.
        unsafe {
            if CFGetTypeID(array.0) != CFArrayGetTypeID() {
                return Vec::new();
            }
            (0..CFArrayGetCount(array.0).min(max))
                .filter_map(|i| {
                    let item = CFArrayGetValueAtIndex(array.0, i);
                    (!item.is_null() && CFGetTypeID(item) == AXUIElementGetTypeID())
                        .then(|| Self(CFRetain(item)))
                })
                .collect()
        }
    }

    fn is_paste(&self) -> bool {
        if !self
            .text("AXMenuItemCmdChar")
            .is_some_and(|key| key.eq_ignore_ascii_case("V"))
        {
            return false;
        }
        let Some(modifiers) = self.attribute("AXMenuItemCmdModifiers") else {
            return false;
        };
        let Some(enabled) = self.attribute("AXEnabled") else {
            return false;
        };
        let mut flags = -1;
        // SAFETY: both values are retained. kCFNumberSInt32Type (3) writes an i32.
        unsafe {
            if CFGetTypeID(modifiers.0) != CFNumberGetTypeID()
                || CFNumberGetValue(modifiers.0, 3, &mut flags) == 0
                || flags != 0
                || CFEqual(enabled.0, kCFBooleanTrue) == 0
            {
                return false;
            }
        }
        self.text("AXTitle").as_deref() == Some("Paste")
            || self.text("AXIdentifier").as_deref() == Some("paste:")
    }
}

const UNAVAILABLE: &str = "Select text in an accessible, non-private field and try again.";
const MANUAL: &str = "This field doesn’t expose a standard Paste action. Paste manually.";
pub(crate) struct Focus {
    pid: i32,
    app: Value,
    field: Value,
}

impl Focus {
    pub(crate) fn capture() -> Result<Self, &'static str> {
        // SAFETY: the trust check takes no arguments and never opens a permission prompt.
        if unsafe { AXIsProcessTrusted() } == 0 {
            return Err(
                "Allow copied.md in System Settings → Privacy & Security → Accessibility to use this action.",
            );
        }
        let front = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .ok_or(UNAVAILABLE)?;
        let pid = front.processIdentifier();
        let bundle = front
            .bundleIdentifier()
            .ok_or(UNAVAILABLE)?
            .to_string()
            .to_ascii_lowercase();
        if pid <= 0
            || u32::try_from(pid).ok() == Some(std::process::id())
            || [
                "terminal",
                "iterm",
                "warp",
                "ghostty",
                "alacritty",
                "kitty",
                "wezterm",
            ]
            .iter()
            .any(|s| bundle.contains(s))
        {
            return Err(UNAVAILABLE);
        }
        // SAFETY: positive process identifier, checked for null before taking ownership.
        let element = unsafe { AXUIElementCreateApplication(pid) };
        if element.is_null() {
            return Err(UNAVAILABLE);
        }
        let app = Value(element);
        // SAFETY: app is an owned AXUIElement.
        unsafe {
            AXUIElementSetMessagingTimeout(app.0, 0.15);
        }
        let field = app.attribute("AXFocusedUIElement").ok_or(UNAVAILABLE)?;
        // SAFETY: ensure the attribute is an AX element before further calls.
        if unsafe { CFGetTypeID(field.0) != AXUIElementGetTypeID() } {
            return Err(UNAVAILABLE);
        }
        if field.text("AXSubrole").as_deref() == Some("AXSecureTextField")
            || !matches!(
                field.text("AXRole").as_deref(),
                Some("AXTextField" | "AXTextArea" | "AXStaticText" | "AXWebArea" | "AXComboBox")
            )
        {
            return Err(UNAVAILABLE);
        }
        Ok(Self { pid, app, field })
    }

    pub(crate) fn selection(&self) -> Result<String, &'static str> {
        let text = self
            .field
            .text("AXSelectedText")
            .filter(|s| !s.trim().is_empty())
            .ok_or(UNAVAILABLE)?;
        self.unchanged().then_some(text).ok_or(UNAVAILABLE)
    }

    fn unchanged(&self) -> bool {
        let Ok(current) = Self::capture() else {
            return false;
        };
        // SAFETY: both fields are live AX elements.
        self.pid == current.pid && unsafe { CFEqual(self.field.0, current.field.0) != 0 }
    }

    pub(crate) fn paste(&self, still_current: impl FnOnce() -> bool) -> Result<(), &'static str> {
        if !matches!(
            self.field.text("AXRole").as_deref(),
            Some("AXTextField" | "AXTextArea" | "AXComboBox")
        ) {
            return Err(MANUAL);
        }
        let attr = NSString::from_str("AXValue");
        let mut editable = 0;
        // SAFETY: the element passed the type check, key and boolean out-pointer live through the call.
        if unsafe {
            AXUIElementIsAttributeSettable(
                self.field.0,
                ptr::from_ref(&*attr).cast(),
                &mut editable,
            )
        } != 0
            || editable == 0
        {
            return Err(MANUAL);
        }
        let deadline = Instant::now() + Duration::from_millis(450);
        let bar = self.app.attribute("AXMenuBar").ok_or(MANUAL)?;
        for menu in bar.children(16) {
            for child in menu.children(1) {
                for item in child.children(64) {
                    if Instant::now() > deadline {
                        return Err(MANUAL);
                    }
                    if !item.is_paste() {
                        continue;
                    }
                    if !self.unchanged() || !still_current() {
                        return Err("Focus or clipboard changed. Paste cancelled.");
                    }
                    let action = NSString::from_str("AXPress");
                    // SAFETY: the enabled Paste menu item is an owned AX element. Never retry an ambiguous failure.
                    return (unsafe {
                        AXUIElementPerformAction(item.0, ptr::from_ref(&*action).cast())
                    } == 0)
                        .then_some(())
                        .ok_or("Paste could not be confirmed. Check the field before retrying.");
                }
            }
        }
        Err(MANUAL)
    }
}
