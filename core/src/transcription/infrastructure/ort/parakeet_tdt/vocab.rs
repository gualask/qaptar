use std::io::{BufRead, BufReader};
use std::path::Path;

use crate::shared::kernel::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct Vocabulary {
    id_to_token: Vec<String>,
    blank_id: usize,
}

impl Vocabulary {
    pub fn from_file(path: &Path) -> AppResult<Self> {
        let file =
            std::fs::File::open(path).map_err(|e| AppError::io_path("open vocab", path, e))?;
        let reader = BufReader::new(file);
        let mut id_to_token = Vec::new();
        for line in reader.lines() {
            let line = line.map_err(|e| AppError::io_path("read vocab", path, e))?;
            let parts: Vec<&str> = line.splitn(2, ' ').collect();
            if parts.len() != 2 {
                continue;
            }
            let token = parts[0].to_string();
            let id: usize = parts[1]
                .parse()
                .map_err(|e| AppError::invalid_input(format!("invalid vocab ID `{line}`: {e}")))?;
            if id >= id_to_token.len() {
                id_to_token.resize(id + 1, String::new());
            }
            id_to_token[id] = token.clone();
        }

        if id_to_token.is_empty() {
            return Err(AppError::invalid_input("empty vocab file"));
        }

        let blank_id = id_to_token
            .iter()
            .enumerate()
            .find_map(|(id, tok)| {
                if tok == "<blk>" || tok == "<blank>" {
                    Some(id)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| id_to_token.len().saturating_sub(1));

        Ok(Self {
            id_to_token,
            blank_id,
        })
    }

    pub fn size(&self) -> usize {
        self.id_to_token.len()
    }

    pub fn blank_id(&self) -> usize {
        self.blank_id
    }

    pub fn id_to_text(&self, id: usize) -> Option<&str> {
        self.id_to_token.get(id).map(String::as_str)
    }
}
