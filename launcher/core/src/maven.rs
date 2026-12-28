//! Maven coordinates (`group:artifact:version[:classifier][@ext]`) to repository paths.

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coordinate {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub extension: String,
}

impl Coordinate {
    pub fn parse(s: &str) -> Result<Self> {
        let (main, ext) = match s.split_once('@') {
            Some((m, e)) => (m, e.to_string()),
            None => (s, "jar".to_string()),
        };
        let parts: Vec<&str> = main.split(':').collect();
        if parts.len() < 3 || parts.len() > 4 || parts.iter().any(|p| p.is_empty()) {
            return Err(Error::Invalid(format!("bad maven coordinate: {s}")));
        }
        Ok(Self {
            group: parts[0].to_string(),
            artifact: parts[1].to_string(),
            version: parts[2].to_string(),
            classifier: parts.get(3).map(|c| c.to_string()),
            extension: ext,
        })
    }

    /// Relative path inside a maven repository, always with `/` separators.
    pub fn path(&self) -> String {
        let file = match &self.classifier {
            Some(c) => format!("{}-{}-{}.{}", self.artifact, self.version, c, self.extension),
            None => format!("{}-{}.{}", self.artifact, self.version, self.extension),
        };
        format!(
            "{}/{}/{}/{}",
            self.group.replace('.', "/"),
            self.artifact,
            self.version,
            file
        )
    }

    /// Key that identifies "the same library" regardless of version, used when a
    /// loader profile overrides a vanilla library (e.g. Fabric's ASM).
    pub fn identity(&self) -> String {
        match &self.classifier {
            Some(c) => format!("{}:{}:{}", self.group, self.artifact, c),
            None => format!("{}:{}", self.group, self.artifact),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain() {
        let c = Coordinate::parse("net.fabricmc:fabric-loader:0.18.4").unwrap();
        assert_eq!(c.path(), "net/fabricmc/fabric-loader/0.18.4/fabric-loader-0.18.4.jar");
    }

    #[test]
    fn classifier_and_ext() {
        let c = Coordinate::parse("org.lwjgl:lwjgl:3.3.3:natives-windows@zip").unwrap();
        assert_eq!(c.path(), "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.zip");
        assert_eq!(c.identity(), "org.lwjgl:lwjgl:natives-windows");
    }

    #[test]
    fn rejects_garbage() {
        assert!(Coordinate::parse("nope").is_err());
        assert!(Coordinate::parse("a::c").is_err());
    }
}
