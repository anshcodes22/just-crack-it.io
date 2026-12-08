/// Normalizes CRLF line endings while preserving every line's exact leading indentation.
pub fn prepare_typer_text(raw: &str, _trim_auto_indent: bool) -> String {
    raw.replace("\r\n", "\n")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TyperStep {
    Char(char),
    Newline { indent: String },
}

/// Tokenizes code into characters and atomic `Newline { indent }` steps so indentation stays exact across all languages.
pub fn build_typer_steps(raw: &str) -> Vec<TyperStep> {
    let normalized = prepare_typer_text(raw, false);
    let mut lines = normalized.split('\n');
    let mut steps = Vec::new();

    if let Some(first) = lines.next() {
        for ch in first.chars() {
            steps.push(TyperStep::Char(ch));
        }
    }

    for line in lines {
        let indent_end = line.find(|c| c != ' ' && c != '\t').unwrap_or(line.len());
        let indent = line[..indent_end].to_string();
        steps.push(TyperStep::Newline { indent });
        for ch in line[indent_end..].chars() {
            steps.push(TyperStep::Char(ch));
        }
    }

    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_typer_steps_preserves_python_indentation_and_dedents() {
        let python = "class Solution:\n    def f(self):\n        if a:\n            return 1\n        return 0";
        let steps = build_typer_steps(python);
        let newlines: Vec<String> = steps
            .iter()
            .filter_map(|s| match s {
                TyperStep::Newline { indent } => Some(indent.clone()),
                TyperStep::Char(_) => None,
            })
            .collect();
        assert_eq!(
            newlines,
            vec!["    ", "        ", "            ", "        "]
        );
    }

    #[test]
    fn prepare_typer_text_normalizes_crlf_without_stripping_indent() {
        let code = "fn solve() {\r\n    return;\r\n}";
        assert_eq!(
            prepare_typer_text(code, true),
            "fn solve() {\n    return;\n}"
        );
        assert_eq!(
            prepare_typer_text(code, false),
            "fn solve() {\n    return;\n}"
        );
    }
}
