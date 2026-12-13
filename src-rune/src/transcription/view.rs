use super::{TranscriptionHost, job_view, runs_view, toolbar_view};
use crate::ui::layout::{columns, page, section_fill, section_scroll};
use rune::El;

/// The width of the column with the jobs.
const SIDE_WIDTH: f32 = 340.;

/// The transcription screen: the WAV and the options on a strip, the chosen
/// job on the left, all the jobs on the right.
pub fn render<S: TranscriptionHost>(state: &S, layer: &mut Vec<El>) -> El {
    page(
        toolbar_view::render(state, layer),
        columns(
            section_fill("Lavoro", job_view::job(state)),
            SIDE_WIDTH,
            section_scroll(
                "runs",
                "Lavori",
                [runs_view::list::<S>(state.transcription())],
            ),
        ),
    )
}
