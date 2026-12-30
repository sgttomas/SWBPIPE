//! macOS asks an application before ending it for the menu, its key, the Dock or a log out.
//! The window library leaves that question unanswered, and macOS takes no answer for consent.
use crate::close_command;
use block2::{Block, RcBlock};
use objc2::{
    class, ffi, msg_send,
    runtime::{AnyObject, Imp, Sel},
    sel,
};
use std::{ffi::c_void, sync::OnceLock};
use tauri::{AppHandle, Wry};

static APP: OnceLock<AppHandle<Wry>> = OnceLock::new();

// Why: These are AppKit's own numbers for NSApplicationTerminateReply.
const NOW: usize = 1;
const LATER: usize = 2;

extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    let app = APP.get().expect("installed before the application can be asked");
    if close_command::request_termination(app) { NOW } else { LATER }
}

pub(crate) fn install(app: &AppHandle<Wry>) -> Result<(), String> {
    APP.set(app.clone()).map_err(|_| "Already answering macOS")?;
    // Why: The signature is NSUInteger (id, SEL, id). AppKit calls it only on the main thread.
    let added = unsafe {
        let shared: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![shared, delegate];
        if delegate.is_null() {
            return Err("The application has no delegate to answer macOS".into());
        }
        type Answer = extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize;
        let answer = std::mem::transmute::<Answer, Imp>(should_terminate as Answer);
        let class = ffi::object_getClass(delegate).cast_mut();
        ffi::class_addMethod(class, sel!(applicationShouldTerminate:), answer, c"Q@:@".as_ptr())
    };
    // Why: A library that starts answering for itself would bypass the question about unsaved work.
    added.as_bool().then_some(()).ok_or_else(|| {
        "The window library already answers when macOS asks to quit. Unsaved work would not be guarded.".into()
    })
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: *const c_void;
    fn CFRunLoopGetMain() -> *mut c_void;
    fn CFRunLoopPerformBlock(run_loop: *mut c_void, mode: *const c_void, block: &Block<dyn Fn()>);
    fn CFRunLoopWakeUp(run_loop: *mut c_void);
}

// Why: Quitting inside a callback of the window library would enter that callback again.
pub(crate) fn on_main_loop(act: impl Fn() + Send + 'static) {
    // Why: The main dispatch queue stops while macOS waits for our answer. The run loop does not.
    unsafe {
        let main = CFRunLoopGetMain();
        CFRunLoopPerformBlock(main, kCFRunLoopCommonModes, &RcBlock::new(act));
        CFRunLoopWakeUp(main);
    }
}

pub(crate) fn reply(quit: bool) {
    on_main_loop(move || unsafe {
        let shared: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![shared, replyToApplicationShouldTerminate: quit];
    });
}
