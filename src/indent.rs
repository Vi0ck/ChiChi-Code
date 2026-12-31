pub const UNIT_DEFAULT: &str = "    ";

pub fn unit(lang: &str) -> &'static str {
    match lang {
        "js" | "jsx" | "ts" | "tsx" | "json" | "html" | "css" | "yaml" | "yml" | "rb" | "lua" => "  ",
        "go" | "makefile" => "\t",
        _ => UNIT_DEFAULT,
    }
}

/// Texto a insertar al presionar Enter, dado lo que hay antes y después del cursor.
/// Devuelve (texto, cuántos caracteres avanza el cursor).
pub fn newline(before: &str, after: &str, lang: &str) -> (String, usize) {
    let line = before.rsplit('\n').next().unwrap_or("");
    let base: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let t = line.trim_end();
    let opens = t.ends_with(['{', '[', '('])
        || match lang {
            "py" => t.ends_with(':'),
            "yaml" | "yml" => t.ends_with(':'),
            "lua" => t.ends_with("then") || t.ends_with("do") || t.trim_start().starts_with("function"),
            "rb" => t.ends_with(" do") || t.trim_start().starts_with("def "),
            "sh" => t.ends_with("then") || t.ends_with("do"),
            "html" | "xml" => t.ends_with('>') && !t.contains("</") && !t.ends_with("/>"),
            _ => false,
        };
    let mut out = format!("\n{base}");
    if opens {
        out.push_str(unit(lang));
    }
    let advance = out.chars().count();
    // Entre {} el cierre baja a su propia línea
    if opens && after.starts_with(['}', ']', ')']) {
        out.push('\n');
        out.push_str(&base);
    }
    (out, advance)
}
