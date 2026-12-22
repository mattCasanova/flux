use std::error::Error;

// Each error's message leaves its cause out, so the chain reads once:
// "the engine would not start: the GPU would not open: out of memory".
#[must_use]
pub fn chain(error: &(dyn Error + 'static)) -> String {
    let mut links = vec![error.to_string()];
    let mut next = error.source();
    while let Some(link) = next {
        links.push(link.to_string());
        next = link.source();
    }
    links.join(": ")
}
