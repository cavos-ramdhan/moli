use super::*;

fn run_large_stack_dom_test<F>(thread_name: &'static str, test: F)
where
    F: FnOnce() + Send + 'static,
{
    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .expect("large-stack DOM test thread should spawn")
        .join()
        .expect("large-stack DOM test thread should finish");
}

mod detached_adoption;
mod dom_parser;
mod files_and_transfer;
#[cfg(feature = "devtools")]
mod mouse_click_target;
#[cfg(feature = "devtools")]
mod pointer_and_mouse;
mod rendered_text;
mod style_and_geometry;
mod xpath_and_selectors;
