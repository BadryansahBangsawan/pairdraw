//! Waiting for a web view on macOS. Its answers come through the main run loop, which is winit's too: an event that
//! comes while another is handled is queued for the loop's default mode, and winit ends the app when that turn comes
//! before the first event is done. So a wait never runs the loop in that mode.

use std::time::Duration;

use objc2_app_kit::NSModalPanelRunLoopMode;
use objc2_core_foundation::{CFRunLoop, CFRunLoopMode};

/// How long a turn waits for something to happen.
const TURN: Duration = Duration::from_millis(5);

/// The mode the system's own dialogs wait in. Web views answer in it, and winit keeps its queued events back until the
/// loop is in its default mode again.
fn mode() -> &'static CFRunLoopMode {
    // SAFETY: a constant of AppKit. `NSString` and `CFString` are the same object under two names.
    unsafe { &*std::ptr::from_ref(NSModalPanelRunLoopMode).cast() }
}

/// Lets the system deliver what waits for the web views, and comes back after a moment.
pub fn turn() {
    let Some(run_loop) = CFRunLoop::current() else {
        std::thread::sleep(TURN);
        return;
    };
    // What is there for every wait is there in this one too. AppKit sees to it itself once the app runs.
    run_loop.add_common_mode(Some(mode()));
    CFRunLoop::run_in_mode(Some(mode()), TURN.as_secs_f64(), true);
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use block2::{Block, RcBlock};
    use objc2_core_foundation::{
        CFAbsoluteTime, CFRetained, CFRunLoop, CFRunLoopMode, CFRunLoopTimer,
        kCFRunLoopCommonModes, kCFRunLoopDefaultMode,
    };

    use super::turn;

    /// As winit queues an event (`RunLoop::queue_closure`), and WebKit an answer.
    fn queue(mode: Option<&'static CFRunLoopMode>) -> Rc<Cell<bool>> {
        unsafe extern "C" {
            fn CFRunLoopPerformBlock(
                run_loop: &CFRunLoop,
                mode: Option<&CFRunLoopMode>,
                block: &Block<dyn Fn()>,
            );
        }
        let ran = Rc::new(Cell::new(false));
        let block = {
            let ran = Rc::clone(&ran);
            RcBlock::new(move || ran.set(true))
        };
        let run_loop: CFRetained<CFRunLoop> = CFRunLoop::current().expect("run loop");
        // SAFETY: the mode is a string of the system, and the run loop keeps the block.
        unsafe { CFRunLoopPerformBlock(&run_loop, mode, &block) };
        ran
    }

    unsafe extern "C-unwind" fn nothing(_: *mut CFRunLoopTimer, _: *mut std::ffi::c_void) {}

    /// The app's run loop always holds something for every wait. One with nothing comes back at once, without a look at
    /// what is queued.
    fn hold_something() {
        const NEVER: CFAbsoluteTime = 1e10;
        // SAFETY: a timer of the default allocator without a context, whose callback uses nothing.
        let timer = unsafe {
            CFRunLoopTimer::new(None, NEVER, 0.0, 0, 0, Some(nothing), std::ptr::null_mut())
        };
        // SAFETY: a constant of the system.
        let common = unsafe { kCFRunLoopCommonModes };
        CFRunLoop::current()
            .expect("run loop")
            .add_timer(timer.as_deref(), common);
    }

    #[test]
    fn a_wait_leaves_the_events_of_the_window_queued() {
        // SAFETY: constants of the system.
        let (default, common) = unsafe { (kCFRunLoopDefaultMode, kCFRunLoopCommonModes) };
        hold_something();
        turn();
        let (event, answer) = (queue(default), queue(common));
        for _ in 0..3 {
            turn();
        }
        assert!(answer.get(), "the answer of a web view arrives");
        assert!(!event.get(), "an event came in the middle of another");
        CFRunLoop::run_in_mode(default, 0.005, true);
        assert!(event.get(), "it comes once the first is done");
    }
}
