//! The GGUF files Qaptar runs, and how to tell them among files found on
//! the computer: by size and blake3 hash, never by name.

use std::path::PathBuf;

use crate::transcription::domain::TranscriptionModel;

/// What a catalog file is: a model, the speech detector that every run
/// uses beside its model, or the diarizer that finds who speaks when for a
/// run with `speaker_lines`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogItem {
    Model(TranscriptionModel),
    SpeechDetector,
    Diarizer,
}

/// An item's file in a Hugging Face repository, at the commit it was hashed at.
#[derive(Debug)]
pub struct CatalogFile {
    pub item: CatalogItem,
    pub repo_id: &'static str,
    pub commit: &'static str,
    pub file_name: &'static str,
    pub size: u64,
    pub blake3: &'static str,
}

const CATALOG: [CatalogFile; 4] = [
    CatalogFile {
        item: CatalogItem::Model(TranscriptionModel::Cohere),
        repo_id: "handy-computer/cohere-transcribe-2.0-gguf",
        commit: "c5ee570b152bafdede71a08da15a10526d889209",
        file_name: "cohere-transcribe-2.0-Q4_K_M.gguf",
        size: 1_404_711_296,
        blake3: "5341dc70d8ae14b695ac9042e7f1f028cae9c7325951f36da40b3bd0907254a6",
    },
    CatalogFile {
        item: CatalogItem::Model(TranscriptionModel::CohereNano),
        repo_id: "handy-computer/cohere-transcribe-2.0-nano-gguf",
        commit: "e964315c3683c5c767418452ccce0819f455ac11",
        file_name: "cohere-transcribe-2.0-nano-Q8_0.gguf",
        size: 527_797_280,
        blake3: "b315805991ad6f59f678c55b2e3e2572f368cc155a4a23fba15dc0ea57c10999",
    },
    CatalogFile {
        item: CatalogItem::SpeechDetector,
        repo_id: "handy-computer/silero-vad-v6.2-gguf",
        commit: "a9b2d61c20ae4ddf3644edb34969e8185a485448",
        file_name: "silero-vad-v6.2-F32.gguf",
        size: 1_241_056,
        blake3: "e69eab2ab2124a0d9d056466adec904d447b4298591def251f4fc64c854dc50b",
    },
    CatalogFile {
        item: CatalogItem::Diarizer,
        repo_id: "handy-computer/Nemotron-3-Diarization-gguf",
        commit: "dfb4385f5adcd8a108821404b787dbf3835b4590",
        file_name: "Nemotron-3-Diarization-Q8_0.gguf",
        size: 108_664_384,
        blake3: "29875f1203d77c9b2f747bd87537b9e42dc672f2a043f854178ec31a8e8785ae",
    },
];

pub fn catalog_file(item: CatalogItem) -> &'static CatalogFile {
    CATALOG
        .iter()
        .find(|file| file.item == item)
        .expect("every item is in the catalog")
}

/// The models to choose from, each with its file.
pub fn catalog_models() -> impl Iterator<Item = (TranscriptionModel, &'static CatalogFile)> {
    CATALOG.iter().filter_map(|file| match file.item {
        CatalogItem::Model(model) => Some((model, file)),
        CatalogItem::SpeechDetector | CatalogItem::Diarizer => None,
    })
}

/// The files of a run, each in its role: the model's, the speech
/// detector's that every run uses beside it, and the diarizer's for a run
/// with `speaker_lines`. Catalog entries before they are found, paths
/// after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFiles<T> {
    pub model: T,
    pub speech_detector: T,
    pub diarizer: Option<T>,
}

impl<T> RunFiles<T> {
    /// Every file, the model's first.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        [&self.model, &self.speech_detector]
            .into_iter()
            .chain(self.diarizer.as_ref())
    }

    /// Each file in its role turned by `f`, in the order of `iter`, up to
    /// the first that fails.
    pub fn try_map<U, E>(self, mut f: impl FnMut(T) -> Result<U, E>) -> Result<RunFiles<U>, E> {
        Ok(RunFiles {
            model: f(self.model)?,
            speech_detector: f(self.speech_detector)?,
            diarizer: self.diarizer.map(&mut f).transpose()?,
        })
    }
}

/// The catalog files a run with `model` needs: the diarizer's only when
/// the run has `speaker_lines`.
pub fn run_files(model: TranscriptionModel, speaker_lines: bool) -> RunFiles<&'static CatalogFile> {
    RunFiles {
        model: catalog_file(CatalogItem::Model(model)),
        speech_detector: catalog_file(CatalogItem::SpeechDetector),
        diarizer: speaker_lines.then(|| catalog_file(CatalogItem::Diarizer)),
    }
}

/// A file found on the computer, with its blake3 hash in hex.
#[derive(Debug, Clone)]
pub struct HashedFile {
    pub path: PathBuf,
    pub blake3: String,
}

/// The sizes worth hashing: a file of any other size is no catalog file.
pub fn catalog_sizes() -> Vec<u64> {
    let mut sizes: Vec<u64> = CATALOG.iter().map(|file| file.size).collect();
    sizes.sort_unstable();
    sizes.dedup();
    sizes
}

/// The catalog items `found` holds, each with the first file that is it.
pub fn match_files(found: &[HashedFile]) -> Vec<(CatalogItem, PathBuf)> {
    CATALOG
        .iter()
        .filter_map(|entry| {
            let file = found.iter().find(|file| file.blake3 == entry.blake3)?;
            Some((entry.item, file.path.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COHERE: CatalogItem = CatalogItem::Model(TranscriptionModel::Cohere);
    const NANO: CatalogItem = CatalogItem::Model(TranscriptionModel::CohereNano);

    fn found(path: &str, item: CatalogItem) -> HashedFile {
        HashedFile {
            path: PathBuf::from(path),
            blake3: catalog_file(item).blake3.to_string(),
        }
    }

    #[test]
    fn a_renamed_file_is_found_by_its_hash() {
        let files = [
            found("a/model.bin", NANO),
            found("a/detector.bin", CatalogItem::SpeechDetector),
        ];

        assert_eq!(
            match_files(&files),
            vec![
                (NANO, PathBuf::from("a/model.bin")),
                (CatalogItem::SpeechDetector, PathBuf::from("a/detector.bin")),
            ]
        );
    }

    #[test]
    fn a_file_with_another_hash_does_not_count() {
        let mut file = found("cohere.gguf", COHERE);
        file.blake3 = "0".repeat(64);

        assert!(match_files(&[file]).is_empty());
    }

    #[test]
    fn of_two_copies_the_first_found_is_used() {
        let files = [found("first.gguf", COHERE), found("second.gguf", COHERE)];

        assert_eq!(match_files(&files)[0].1, PathBuf::from("first.gguf"));
    }

    #[test]
    fn every_item_has_one_entry_with_its_own_size_and_hash() {
        for item in [
            COHERE,
            NANO,
            CatalogItem::SpeechDetector,
            CatalogItem::Diarizer,
        ] {
            assert_eq!(catalog_file(item).item, item);
        }
        assert_eq!(catalog_sizes().len(), CATALOG.len());
        assert!(CATALOG.iter().all(|file| file.blake3.len() == 64));
        let mut hashes: Vec<_> = CATALOG.iter().map(|file| file.blake3).collect();
        hashes.dedup();
        assert_eq!(hashes.len(), CATALOG.len());
    }

    #[test]
    fn a_run_needs_its_model_the_speech_detector_and_for_its_lines_the_diarizer() {
        let items = |speaker_lines| -> Vec<CatalogItem> {
            run_files(TranscriptionModel::CohereNano, speaker_lines)
                .iter()
                .map(|file| file.item)
                .collect()
        };
        let in_their_roles = run_files(TranscriptionModel::CohereNano, true);

        assert_eq!(items(false), [NANO, CatalogItem::SpeechDetector]);
        assert_eq!(
            items(true),
            [NANO, CatalogItem::SpeechDetector, CatalogItem::Diarizer]
        );
        assert_eq!(in_their_roles.model.item, NANO);
        assert_eq!(
            in_their_roles.speech_detector.item,
            CatalogItem::SpeechDetector
        );
        assert_eq!(
            in_their_roles.diarizer.map(|file| file.item),
            Some(CatalogItem::Diarizer)
        );
    }
}
