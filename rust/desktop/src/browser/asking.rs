//! Asking the page of the built-in browser. A page answers when it can, up to a minute later, and its answers come through
//! the thread of the window. The questions are futures that this thread looks at now and then; [`PageOfCall`] lets the
//! call of an agent wait for them without holding the window.

use std::pin::Pin;
use std::rc::Rc;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};

use app_browser::webview::{PageQuestion, ScriptRequest, Webview, WebviewChannel};
use core_editor::later;
use serde_json::Value;

/// Goes on with the answer as far as it can get now.
pub fn look<T>(answer: Pin<&mut (impl Future<Output = T> + ?Sized)>) -> Option<T> {
    match answer.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

/// The title a page is asked for, kept between two looks.
pub type Title = Pin<Box<dyn Future<Output = String>>>;

/// The title in `answer`, once the page gives it: like 0.22.5, without a limit. Empty when the page is gone.
pub async fn title_in(answer: mpsc::Receiver<String>) -> String {
    loop {
        match answer.try_recv() {
            Ok(title) => return serde_json::from_str(&title).unwrap_or_default(),
            Err(mpsc::TryRecvError::Disconnected) => return String::new(),
            Err(mpsc::TryRecvError::Empty) => a_moment().await,
        }
    }
}

/// Until the next look.
pub async fn a_moment() {
    let mut looked = false;
    std::future::poll_fn(|_| {
        if std::mem::replace(&mut looked, true) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}

/// What a call waits for that asked the page, for [`later`]. A call asks once, so there is one name for all.
pub const PAGE_ANSWER: &str = "an answer of the page";

/// The page as the call of an agent sees it: the call is taken back while the page works out an answer, and runs again
/// with it.
pub struct PageOfCall(pub Rc<dyn Webview>);

impl PageOfCall {
    fn answer(&self, question: PageQuestion) -> Result<Value, String> {
        let answer = later::look_for(PAGE_ANSWER.to_owned(), || self.0.ask(question));
        if later::lacks() {
            return Err("The page has not answered yet".to_owned());
        }
        // What the answer is for is done now and not taken back.
        later::settle();
        answer.unwrap_or_else(|| Err("The page did not answer in time.".to_owned()))
    }
}

impl Webview for PageOfCall {
    fn open(&self, url: &str) -> Result<(), String> {
        self.0.open(url)
    }

    fn navigate(&self, url: &str) -> Result<(), String> {
        self.0.navigate(url)
    }

    fn back(&self) -> Result<(), String> {
        self.0.back()
    }

    fn forward(&self) -> Result<(), String> {
        self.0.forward()
    }

    fn reload(&self) -> Result<(), String> {
        self.0.reload()
    }

    fn set_zoom(&self, percent: f64) -> Result<(), String> {
        self.0.set_zoom(percent)
    }

    fn set_device(&self, width: f64, height: f64) -> Result<(), String> {
        self.0.set_device(width, height)
    }

    fn close(&self) -> Result<(), String> {
        self.0.close()
    }

    fn evaluate(&self, request: &ScriptRequest) -> Result<Value, String> {
        if !later::is_held() {
            return self.0.evaluate(request);
        }
        self.answer(PageQuestion::Script(request.clone()))
    }

    fn screenshot(&self, kind: &str) -> Result<Value, String> {
        if !later::is_held() {
            return self.0.screenshot(kind);
        }
        self.answer(PageQuestion::Picture(kind.to_owned()))
    }

    fn listen(
        &self,
        channel: WebviewChannel,
        handler: Box<dyn FnMut(Value) + 'static>,
    ) -> Result<Box<dyn FnOnce()>, String> {
        self.0.listen(channel, handler)
    }

    fn schedule(&self, ms: f64, on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
        self.0.schedule(ms, on_time)
    }

    fn at_rest(&self) -> Option<bool> {
        self.0.at_rest()
    }

    fn pump(&self) {
        self.0.pump();
    }
}
