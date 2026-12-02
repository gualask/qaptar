mod merge_timestamped_chunks;
pub(super) use merge_timestamped_chunks::merge_timestamped_chunks;
mod run_state;
mod run_state_path;
mod run_store;
mod wav_decode;

pub use run_state::{
    apply_options_patch, compute_chunk_plan, generate_final_txt_if_complete, load_run_state,
    new_run_state, recover_orphan_bak_files_in_dir, save_run_state_atomic, validate_override_patch,
};
pub use run_state_path::{compute_run_state_path, transcription_runs_dir};
pub use run_store::{
    archive_run_files, clean_old_runs_in_dir, delete_run_files, list_runs_in_dir,
    TranscriptionRunListItem, TranscriptionRunListResponse,
};
pub use wav_decode::load_wav_as_mono_16khz_f32;
