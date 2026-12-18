use ide_designer::FormDesign;
use std::collections::HashMap;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CodegenError {
    #[error("no code generator registered for target '{0}'")]
    UnsupportedTarget(String),

    #[error("invalid form design '{form}': {reason}")]
    InvalidDesign { form: String, reason: String },
}

/// Output artifact emitted by a language-specific code generator.
/// Kept strictly separate from user-authored logic files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub relative_path: PathBuf,
    pub content: String,
}

/// Extension point implemented per UI framework target (e.g. `csharp-avalonia`, `cpp-gtk4`).
pub trait CodeGenerator: Send + Sync {
    fn target_id(&self) -> &str;
    fn generate(&self, design: &FormDesign) -> Result<GeneratedFile, CodegenError>;
}

/// Registry mapping `LanguageProfile::codegen_target` names to concrete transpilers.
#[derive(Default)]
pub struct CodegenRegistry {
    generators: HashMap<String, Box<dyn CodeGenerator>>,
}

impl CodegenRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, generator: Box<dyn CodeGenerator>) {
        self.generators
            .insert(generator.target_id().to_ascii_lowercase(), generator);
    }

    pub fn supports(&self, target_id: &str) -> bool {
        self.generators
            .contains_key(&target_id.to_ascii_lowercase())
    }

    pub fn generate(
        &self,
        target_id: &str,
        design: &FormDesign,
    ) -> Result<GeneratedFile, CodegenError> {
        let key = target_id.to_ascii_lowercase();
        let generator = self
            .generators
            .get(&key)
            .ok_or_else(|| CodegenError::UnsupportedTarget(target_id.to_string()))?;
        generator.generate(design)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyGenerator;

    impl CodeGenerator for DummyGenerator {
        fn target_id(&self) -> &str {
            "dummy-ui"
        }

        fn generate(&self, design: &FormDesign) -> Result<GeneratedFile, CodegenError> {
            Ok(GeneratedFile {
                relative_path: PathBuf::from(format!("{}.designer.txt", design.name)),
                content: format!("// Auto-generated for {}\n", design.name),
            })
        }
    }

    #[test]
    fn resolves_registered_generator_case_insensitively() {
        let mut reg = CodegenRegistry::new();
        reg.register(Box::new(DummyGenerator));
        assert!(reg.supports("DUMMY-UI"));

        let form = FormDesign::new_empty("LoginForm");
        let generated = reg.generate("dummy-ui", &form).expect("generate");
        assert_eq!(
            generated.relative_path,
            PathBuf::from("LoginForm.designer.txt")
        );
        assert!(generated.content.contains("LoginForm"));
    }
}
