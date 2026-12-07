//! The GGUF file of each model Qaptar runs, and how to tell it among files
//! found on the computer: by size and blake3 hash, never by name.

use std::path::PathBuf;

use crate::transcription::domain::TranscriptionModel;

/// A model's file in a Hugging Face repository, at the commit it was hashed at.
#[derive(Debug)]
pub struct CatalogModel {
    pub model: TranscriptionModel,
    pub repo_id: &'static str,
    pub commit: &'static str,
    pub file_name: &'static str,
    pub size: u64,
    pub blake3: &'static str,
}

pub const CATALOG: [CatalogModel; 2] = [
    CatalogModel {
        model: TranscriptionModel::Cohere,
        repo_id: "handy-computer/cohere-transcribe-03-2026-gguf",
        commit: "7353b6040bdc1be9e5a3823d99d5fe12afe88264",
        file_name: "cohere-transcribe-03-2026-Q4_K_M.gguf",
        size: 1_558_162_944,
        blake3: "f5df4f042a4f576eca2e62cb8eca643ae87f80df971979091104777c71dc91fe",
    },
    CatalogModel {
        model: TranscriptionModel::Parakeet,
        repo_id: "handy-computer/parakeet-tdt-0.6b-v3-gguf",
        commit: "d8d8c32cb2017c57e5307767343e97870f8a7f53",
        file_name: "parakeet-tdt-0.6b-v3-Q8_0.gguf",
        size: 739_508_576,
        blake3: "519b4255d48552fe4c4d9598cf23668250da7c03c63b38e466074d2c7c35a5f2",
    },
];

pub fn catalog_model(model: TranscriptionModel) -> &'static CatalogModel {
    CATALOG
        .iter()
        .find(|entry| entry.model == model)
        .expect("every model is in the catalog")
}

/// A file found on the computer, with its blake3 hash in hex.
#[derive(Debug, Clone)]
pub struct HashedFile {
    pub path: PathBuf,
    pub blake3: String,
}

/// The sizes worth hashing: a file of any other size is no model's.
pub fn catalog_sizes() -> Vec<u64> {
    let mut sizes: Vec<u64> = CATALOG.iter().map(|entry| entry.size).collect();
    sizes.sort_unstable();
    sizes.dedup();
    sizes
}

/// The models `found` holds, each with the first file that is it.
pub fn match_models(found: &[HashedFile]) -> Vec<(TranscriptionModel, PathBuf)> {
    CATALOG
        .iter()
        .filter_map(|entry| {
            let file = found.iter().find(|file| file.blake3 == entry.blake3)?;
            Some((entry.model, file.path.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(path: &str, model: TranscriptionModel) -> HashedFile {
        HashedFile {
            path: PathBuf::from(path),
            blake3: catalog_model(model).blake3.to_string(),
        }
    }

    #[test]
    fn a_renamed_file_is_found_by_its_hash() {
        let files = [found("a/model.bin", TranscriptionModel::Parakeet)];

        assert_eq!(
            match_models(&files),
            vec![(TranscriptionModel::Parakeet, PathBuf::from("a/model.bin"))]
        );
    }

    #[test]
    fn a_file_with_another_hash_does_not_count() {
        let mut file = found("cohere.gguf", TranscriptionModel::Cohere);
        file.blake3 = "0".repeat(64);

        assert!(match_models(&[file]).is_empty());
    }

    #[test]
    fn of_two_copies_the_first_found_is_used() {
        let files = [
            found("first.gguf", TranscriptionModel::Cohere),
            found("second.gguf", TranscriptionModel::Cohere),
        ];

        assert_eq!(match_models(&files)[0].1, PathBuf::from("first.gguf"));
    }

    #[test]
    fn every_model_has_one_entry_with_its_own_size_and_hash() {
        for model in [TranscriptionModel::Cohere, TranscriptionModel::Parakeet] {
            assert_eq!(catalog_model(model).model, model);
        }
        assert_eq!(catalog_sizes().len(), CATALOG.len());
        assert!(CATALOG.iter().all(|entry| entry.blake3.len() == 64));
        assert_ne!(CATALOG[0].blake3, CATALOG[1].blake3);
    }
}
