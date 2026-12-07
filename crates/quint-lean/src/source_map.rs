//! The source map of `quint parse --source-map`, which places an IR id in a `.qnt` file.

use alloc::{
  collections::BTreeMap,
  format,
  string::{String, ToString},
};

use crate::json::Json;

#[derive(Clone, Debug, Default)]
pub(crate) struct SourceMap {
  files: BTreeMap<String, String>,
  places: BTreeMap<u64, (String, u64, u64)>,
}

impl SourceMap {
  /// Reads the source map. An entry that is not in the expected shape is skipped: it only loses a location.
  pub(crate) fn read(json: &Json) -> SourceMap {
    let mut map = SourceMap::default();
    if let Some(files) = json.get("sourceIndex").and_then(Json::as_object) {
      for (index, path) in files {
        if let Some(path) = path.as_str() {
          map.files.insert(index.clone(), path.to_string());
        }
      }
    }
    if let Some(places) = json.get("map").and_then(Json::as_object) {
      for (id, place) in places {
        let (Ok(id), Some([Json::Number(file), start, ..])) = (id.parse(), place.as_array()) else { continue };
        let (Some(Json::Number(line)), Some(Json::Number(col))) = (start.get("line"), start.get("col")) else {
          continue;
        };
        let (Ok(line), Ok(col)) = (line.parse::<u64>(), col.parse::<u64>()) else { continue };
        map.places.insert(id, (file.clone(), line, col));
      }
    }
    map
  }

  /// `file:line:column`, counting lines and columns from 1.
  pub(crate) fn locate(&self, id: u64) -> Option<String> {
    let (file, line, col) = self.places.get(&id)?;
    let path = self.files.get(file)?;
    Some(format!("{path}:{}:{}", line + 1, col + 1))
  }
}
