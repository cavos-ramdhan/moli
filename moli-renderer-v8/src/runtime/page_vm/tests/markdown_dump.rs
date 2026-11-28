use super::*;
use crate::runtime::page_surface::{RendererContentStripOptions, RendererMarkdownOptions};

mod shadow_dom;

fn options(strip_css: bool) -> RendererMarkdownOptions {
    RendererMarkdownOptions {
        strip: RendererContentStripOptions {
            css: strip_css,
            ..Default::default()
        },
    }
}
