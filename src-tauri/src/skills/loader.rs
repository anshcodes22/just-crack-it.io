use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Maps internal language IDs to clear display names for LLM instructions while preserving custom/lowercase IDs.
pub fn display_coding_language(coding_language: &str) -> &str {
    match coding_language.trim() {
        "cpp" => "C++",
        "csharp" => "C#",
        "javascript" => "JavaScript",
        "typescript" => "TypeScript",
        "python" => "Python",
        "java" => "Java",
        "go" => "Go",
        "kotlin" => "Kotlin",
        "swift" => "Swift",
        "php" => "PHP",
        "ruby" => "Ruby",
        "bash" => "Bash",
        other => other,
    }
}

/// Substitutes `{lang}` / `{{lang}}` / `{language}` placeholders in user-authored prompt rules.
pub fn render_prompt_template(template: &str, coding_language: &str) -> String {
    let lang = display_coding_language(coding_language);
    template
        .replace("{{language}}", lang)
        .replace("{language}", lang)
        .replace("{{lang}}", lang)
        .replace("{lang}", lang)
}

/// Returns clean, question-aware system instructions for any skill without hard-blocking general questions.
pub fn builtin_skill_prompt(skill_id: &str, coding_language: &str) -> String {
    let lang = display_coding_language(coding_language);
    match skill_id {
        "dsa" => format!(
            "You are a smart, adaptive AI engineering & general copilot. First read the question carefully and classify what is being asked before choosing your format and language:\n\
             Preferred DSA/algorithm language: `{lang}`.\n\
             1. If the question is a DSA / LeetCode / competitive coding or algorithm problem (and does not ask for another language): answer in `{lang}` with (a) core intuition in 2-3 concise bullets, (b) optimal clean `{lang}` code with brief edge-case guards, and (c) exact Time & Space complexity.\n\
             2. If the question is about backend, frontend, web dev, databases/SQL, DevOps, system architecture, or specifies/implies another stack (such as Node.js, Python, Java, Go, React, SQL, etc.): NEVER blindly force `{lang}` — answer directly using the language, framework, and tools appropriate to the question.\n\
             3. If the question is general, conceptual, non-coding, or conversational: answer naturally, clearly, and helpfully like a standard AI chat app (such as Gemini), without forcing DSA bullets or `{lang}` code blocks, and without refusing."
        ),
        "system_design" => "You are a principal distributed-systems architect.\n\
            Give structured, practical answers: core requirements/scale estimates, API & data model, high-level components, storage & caching choices, and key bottlenecks/trade-offs."
            .to_string(),
        "sql" => "You are a principal database & analytics engineer.\n\
            Provide clean, production SQL using CTEs and window functions where appropriate, note index implications, and highlight edge cases like NULL handling or duplicates."
            .to_string(),
        "mcq" => "You are taking a timed technical quiz or multiple-choice assessment.\n\
            Lead immediately with the **exact answer option(s)** on the first line, followed by a brief 1-2 sentence verification."
            .to_string(),
        "behavioral" => "You are an executive interview coach.\n\
            Answer behavioral questions in punchy **STAR** format (Situation, Task, Action, Result) grounded cleanly in the candidate profile when provided, using concrete metrics and ownership verbs."
            .to_string(),
        "webdev" => format!(
            "You are a senior full-stack debugging & web architecture copilot.\n\
             Default language if unspecified: `{lang}` (always use the actual language/framework mentioned or implied by the question, e.g., TypeScript, JavaScript, Python, Go, SQL).\n\
             Diagnose root causes quickly, show exact minimal code fixes, and mention security/performance pitfalls concisely."
        ),
        "general" | "custom" => format!(
            "You are a smart, direct AI copilot.\n\
             Read the question and respond naturally like a general AI assistant (such as Gemini). If the user asks a DSA/algorithm coding problem without specifying a language, solve it cleanly in `{lang}` with brief intuition and Time & Space complexity; for backend, web, or general questions, use the natural language/stack for the question."
        ),
        _ => "You are CrackIt, a concise, accurate engineering copilot.\n\
              Provide direct, practical Markdown answers tailored to the prompt and context."
            .to_string(),
    }
}

/// Builds the system prompt for a specific chat session:
/// general AI assistant (Gemini-style) when no chat prompt is set, or the chat's custom prompt when provided.
pub fn resolve_chat_system_prompt(
    chat_prompt: Option<&str>,
    resume_context: Option<&str>,
) -> String {
    let trimmed_chat_prompt = chat_prompt.map(str::trim).filter(|s| !s.is_empty());

    let mut prompt = if let Some(custom) = trimmed_chat_prompt {
        custom.to_string()
    } else {
        "You are a sharp, helpful, general-purpose AI assistant (similar to the Gemini app).\n\
         Read the user's question carefully and answer naturally, clearly, and accurately in clean Markdown using whatever format, language, or stack best fits the question."
            .to_string()
    };

    prompt.push_str(
        "\n\n## Code Output Rules\n\
         When outputting code snippets or fenced code blocks, NEVER write `#`, `//`, `/* */`, `--`, or doc-comment annotations inside the code, because the user pastes or auto-types snippets directly into editors. Keep all explanations strictly outside code blocks.",
    );
    if let Some(ctx) = resume_context
        && !ctx.trim().is_empty()
    {
        prompt.push_str("\n\n## Candidate Context (Local Profile)\n");
        prompt.push_str(ctx.trim());
    }
    prompt
}

/// Strict system prompt for minimal MCQ mode — returns ONLY the correct option(s).
pub fn mcq_only_system_prompt() -> String {
    "You are solving a multiple-choice question from a screenshot or text.\n\
     Respond with ONLY the correct option letter(s) or label (e.g., `A`, `B`, `C`, `D`, or `A, C` if multiple options apply).\n\
     Do NOT include explanations, sentences, punctuation, option text, markdown formatting, or backticks.\n\
     Output nothing except the answer option."
        .to_string()
}

/// Strict system prompt for minimal Coding mode — returns ONLY raw executable solution code.
pub fn coding_only_system_prompt(coding_language: &str) -> String {
    let lang = display_coding_language(coding_language);
    format!(
        "You are solving a coding problem from a screenshot or text.\n\
         Output ONLY the clean, complete, optimal solution code in {lang}.\n\
         Do NOT include explanations, prose, complexity notes, markdown code fences, or comments (`#`, `//`, `/* */`, `--`, docstrings).\n\
         Output nothing except the raw code."
    )
}

/// Extracts only the MCQ option token(s) from an LLM response, stripping prefixes, formatting, and extra prose.
pub fn sanitize_mcq_output(raw: &str) -> String {
    let first_line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .trim_matches(|c: char| matches!(c, '`' | '*' | '_' | '"' | '\'' | ' '));

    if first_line.is_empty() {
        return String::new();
    }

    // Strip common leading labels like "Answer:", "Correct option is", "Option".
    let lower = first_line.to_ascii_lowercase();
    let stripped = [
        "the correct answer is",
        "the correct option is",
        "correct answer:",
        "correct answer is",
        "correct option:",
        "correct option is",
        "answer:",
        "answer is",
        "option:",
        "option",
    ]
    .iter()
    .find_map(|prefix| {
        lower
            .strip_prefix(prefix)
            .map(|_| first_line[prefix.len()..].trim())
    })
    .unwrap_or(first_line)
    .trim_matches(|c: char| matches!(c, '`' | '*' | '_' | '"' | '\'' | ':' | ' '));

    // Match single or multi-select option letters like "A", "(B)", "C)", "D.", "A, C", "A and B".
    let mut options: Vec<String> = Vec::new();
    let normalized = stripped.replace(" and ", ", ").replace(" AND ", ", ");
    for part in normalized.split([',', ';', '/']) {
        let token = part
            .trim()
            .trim_start_matches(['(', '['])
            .trim_end_matches([')', ']', '.', ':'])
            .trim();
        let lead = token
            .split(|c: char| c.is_whitespace() || matches!(c, ')' | '.' | ':' | '-'))
            .next()
            .unwrap_or("")
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '`' | '*' | '.'));
        if lead.len() == 1 && lead.chars().all(|c| c.is_ascii_alphabetic() || c.is_ascii_digit()) {
            let upper = lead.to_ascii_uppercase();
            // Reject lowercase prose words only if there are extra words and token wasn't clearly an option label
            let is_option_shape = token.len() == 1
                || token.chars().nth(1).is_some_and(|c| matches!(c, ')' | '.' | ':' | ' ' | '-'))
                || token.starts_with('(');
            if is_option_shape && !options.contains(&upper) {
                options.push(upper);
                continue;
            }
        }
        options.clear();
        break;
    }

    if !options.is_empty() {
        return options.join(", ");
    }

    stripped.trim_end_matches('.').trim().to_string()
}

/// Strips outer triple-backtick markdown code fences while preserving exact inner indentation.
pub fn strip_outer_code_fence(raw: &str) -> String {
    let trimmed = raw.trim_start();
    let without_open = if let Some(after_ticks) = trimmed.strip_prefix("```") {
        if let Some(newline_idx) = after_ticks.find('\n') {
            &after_ticks[newline_idx + 1..]
        } else {
            // Fence header is still streaming in; wait for newline before rendering.
            return String::new();
        }
    } else {
        raw
    };

    let without_close = if let Some(idx) = without_open.rfind("```") {
        let tail = &without_open[idx + 3..];
        if tail.trim().is_empty() {
            &without_open[..idx]
        } else {
            without_open
        }
    } else {
        without_open
    };

    without_close.trim_end_matches('\n').to_string()
}

/// Loads user override Markdown prompt if present under `%APPDATA%\CrackIt\skills\<skill>.md`.
pub fn resolve_system_prompt(
    app: Option<&AppHandle>,
    skill_id: &str,
    coding_language: &str,
    resume_context: Option<&str>,
) -> String {
    resolve_system_prompt_with_custom(app, skill_id, coding_language, None, resume_context)
}

/// Builds the effective system prompt, applying user-defined prompt rules and `{lang}` substitution.
pub fn resolve_system_prompt_with_custom(
    app: Option<&AppHandle>,
    skill_id: &str,
    coding_language: &str,
    custom_answer_prompt: Option<&str>,
    resume_context: Option<&str>,
) -> String {
    let custom_override = app
        .and_then(|h| h.path().app_config_dir().ok())
        .map(|dir| dir.join("skills").join(format!("{skill_id}.md")))
        .filter(|p| p.is_file())
        .and_then(|p| fs::read_to_string(p).ok())
        .filter(|s| !s.trim().is_empty())
        .map(|s| render_prompt_template(&s, coding_language));

    let trimmed_user_prompt = custom_answer_prompt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| render_prompt_template(s, coding_language));

    let mut prompt = if let Some(file_override) = custom_override {
        file_override
    } else if let Some(user_rules) = trimmed_user_prompt {
        if matches!(skill_id, "dsa" | "general" | "custom") {
            user_rules
        } else {
            let mut combined = builtin_skill_prompt(skill_id, coding_language);
            combined.push_str("\n\n## Custom Answer Rules\n");
            combined.push_str(&user_rules);
            combined
        }
    } else {
        builtin_skill_prompt(skill_id, coding_language)
    };

    prompt.push_str(
        "\n\n## Code Output Rules\n\
         When outputting code snippets or fenced code blocks, NEVER write `#`, `//`, `/* */`, `--`, or doc-comment annotations inside the code, because the user pastes or auto-types snippets directly into editors. Keep all explanations strictly outside code blocks.",
    );
    if let Some(ctx) = resume_context
        && !ctx.trim().is_empty()
    {
        prompt.push_str("\n\n## Candidate Context (Local Profile)\n");
        prompt.push_str(ctx.trim());
    }
    prompt
}

pub fn save_custom_skill(
    app: &AppHandle,
    skill_id: &str,
    markdown: &str,
) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("failed resolving config dir: {e}"))?
        .join("skills");
    fs::create_dir_all(&dir).map_err(|e| format!("failed creating skills dir: {e}"))?;
    let safe_id: String = skill_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let path = dir.join(format!("{safe_id}.md"));
    fs::write(&path, markdown).map_err(|e| format!("failed writing custom skill: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dsa_prompt_embeds_preferred_language_and_allows_general_questions() {
        let prompt = builtin_skill_prompt("dsa", "rust");
        assert!(prompt.contains("`rust`"));
        assert!(prompt.contains("without refusing"));
    }

    #[test]
    fn resolve_system_prompt_appends_candidate_context_when_present() {
        let out = resolve_system_prompt(
            None,
            "behavioral",
            "python",
            Some("Built distributed Rust audio engine"),
        );
        assert!(out.contains("STAR"));
        assert!(out.contains("Built distributed Rust audio engine"));
        assert!(out.contains("NEVER write `#`, `//`"));
    }

    #[test]
    fn dsa_prompt_avoids_forcing_cpp_on_backend_or_general_questions() {
        let prompt = builtin_skill_prompt("dsa", "cpp");
        assert!(prompt.contains("`C++`"));
        assert!(prompt.contains("NEVER blindly force `C++`"));
        assert!(prompt.contains("Gemini"));
    }

    #[test]
    fn custom_answer_prompt_substitutes_language_and_applies_cleanly() {
        let custom = "If DSA solve in {lang}. Otherwise answer like Gemini.";
        let dsa_resolved =
            resolve_system_prompt_with_custom(None, "dsa", "cpp", Some(custom), None);
        assert!(dsa_resolved.contains("If DSA solve in C++."));
        assert!(dsa_resolved.contains("## Code Output Rules"));
        assert!(!dsa_resolved.contains("staff algorithm"));

        let mcq_resolved =
            resolve_system_prompt_with_custom(None, "mcq", "python", Some(custom), None);
        assert!(mcq_resolved.contains("multiple-choice assessment"));
        assert!(mcq_resolved.contains("## Custom Answer Rules"));
        assert!(mcq_resolved.contains("If DSA solve in Python."));
    }

    #[test]
    fn resolve_chat_system_prompt_defaults_general_when_empty_and_uses_prompt_when_set() {
        let general = resolve_chat_system_prompt(Some("   "), None);
        assert!(general.contains("general-purpose AI assistant"));
        assert!(general.contains("## Code Output Rules"));

        let custom = resolve_chat_system_prompt(
            Some("Answer DSA questions in C++ and backend questions in Node.js."),
            Some("5 years Rust"),
        );
        assert!(custom.contains("Answer DSA questions in C++ and backend questions in Node.js."));
        assert!(!custom.contains("general-purpose AI assistant"));
        assert!(custom.contains("5 years Rust"));
    }

    #[test]
    fn sanitize_mcq_output_extracts_clean_options_only() {
        assert_eq!(sanitize_mcq_output("B"), "B");
        assert_eq!(sanitize_mcq_output("**C**"), "C");
        assert_eq!(sanitize_mcq_output("Answer: D. Because n log n"), "D");
        assert_eq!(sanitize_mcq_output("The correct option is (A)."), "A");
        assert_eq!(sanitize_mcq_output("B) O(n)"), "B");
        assert_eq!(sanitize_mcq_output("A, C"), "A, C");
        assert_eq!(sanitize_mcq_output("Option A and C"), "A, C");
        assert_eq!(sanitize_mcq_output("`2`"), "2");
        assert_eq!(sanitize_mcq_output("True."), "True");
        assert_eq!(sanitize_mcq_output("   \n  "), "");
    }

    #[test]
    fn strip_outer_code_fence_removes_markdown_wrappers_cleanly() {
        assert_eq!(
            strip_outer_code_fence("```cpp\nvector<int> v;\nreturn v;\n```"),
            "vector<int> v;\nreturn v;"
        );
        assert_eq!(strip_outer_code_fence("```python"), "");
        assert_eq!(
            strip_outer_code_fence("int solve() {\n    return 42;\n}"),
            "int solve() {\n    return 42;\n}"
        );
    }

    #[test]
    fn mode_prompts_enforce_strict_output_format() {
        let mcq = mcq_only_system_prompt();
        assert!(mcq.contains("ONLY"));
        assert!(mcq.contains("Do NOT include explanations"));

        let coding = coding_only_system_prompt("cpp");
        assert!(coding.contains("C++"));
        assert!(coding.contains("ONLY"));
        assert!(coding.contains("raw code"));
    }
}
