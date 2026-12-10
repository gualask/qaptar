//! The GGUF files Qaptar runs, and how to tell them among files found on
//! the computer: by size and blake3 hash, never by name.

use std::path::PathBuf;

use crate::transcription::domain::TranscriptionModel;

/// What a catalog file is: a model, or the speech detector that every run
/// uses beside its model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogItem {
    Model(TranscriptionModel),
    SpeechDetector,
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

pub const CATALOG: [CatalogFile; 3] = [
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
];

pub fn catalog_file(item: CatalogItem) -> &'static CatalogFile {
    CATALOG
        .iter()
        .find(|file| file.item == item)
        .expect("every item is in the catalog")
}

/// The files a run with `model` needs: the model's and the speech
/// detector's.
pub fn model_files(model: TranscriptionModel) -> [&'static CatalogFile; 2] {
    [
        catalog_file(CatalogItem::Model(model)),
        catalog_file(CatalogItem::SpeechDetector),
    ]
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
        for item in [COHERE, NANO, CatalogItem::SpeechDetector] {
            assert_eq!(catalog_file(item).item, item);
        }
        assert_eq!(catalog_sizes().len(), CATALOG.len());
        assert!(CATALOG.iter().all(|file| file.blake3.len() == 64));
        let mut hashes: Vec<_> = CATALOG.iter().map(|file| file.blake3).collect();
        hashes.dedup();
        assert_eq!(hashes.len(), CATALOG.len());
    }

    #[test]
    fn a_run_needs_its_model_and_the_speech_detector() {
        let items = model_files(TranscriptionModel::CohereNano).map(|file| file.item);

        assert_eq!(items, [NANO, CatalogItem::SpeechDetector]);
    }
}
