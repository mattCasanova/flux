use flux_renderer::RenderError;
use flux_window::RunError;

#[test]
fn a_failure_to_start_reads_each_cause_once() {
    let failure = RunError::Start(Box::new(RenderError::Device("out of memory".into())));
    assert_eq!(
        flux_log::chain(&failure),
        "the engine would not start: the GPU would not open: out of memory"
    );
}
