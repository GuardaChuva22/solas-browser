//! Vidro sem desfoque não passa: todo painel flutuante translúcido em `ui/*.css` precisa de
//! `backdrop-filter: blur()` na própria regra (ou usar `.glass`, que já tem). O desfoque sobre a página ao
//! vivo é automático a partir daí (BlurSync, em ui/app.js).
//!
//! Exceção de verdade (selo minúsculo, janela com acrílico do Windows): comente dentro da regra
//! `/* sem-blur: motivo */`.
use std::collections::HashMap;

/// Regras já desfocadas por seletor global em ui/app.css.
fn shared(app: &str) -> Vec<String> {
    let i = app.find("body:not(.noglass) :is(").expect("lista global de vidro em app.css");
    let list = &app[i + 23..i + app[i..].find(") {").unwrap()];
    list.split(',').map(|s| s.split(":not").next().unwrap().trim().to_string()).filter(|s| s.starts_with(['.', '#'])).collect()
}

fn decl<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    body.split(';').filter_map(|d| d.split_once(':')).filter(|(k, _)| k.trim() == name).map(|(_, v)| v.trim()).next_back()
}

/// Opacidade de um fundo; `None` = gradiente, imagem ou algo que não dá para saber.
fn alpha(v: &str, vars: &HashMap<String, f32>) -> Option<f32> {
    let v = v.trim();
    if v.contains("gradient(") || v.contains("url(") { return None; }
    if let Some(r) = v.strip_prefix("rgba(") {
        return r.split(')').next()?.rsplit([',', '/']).next()?.trim().parse().ok();
    }
    if v.starts_with("color-mix(") && v.contains("transparent") {
        return v.split('%').next()?.rsplit(' ').next()?.parse::<f32>().ok().map(|p| p / 100.0);
    }
    let name = v.strip_prefix("var(")?.split([',', ')']).next()?;
    vars.get(name).copied()
}

fn strip_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        let end = rest[i..].find("*/").map_or(rest.len(), |e| i + e + 2);
        if rest[i..end].contains("sem-blur:") { out.push_str("--sem-blur: 1;"); }
        rest = &rest[end..];
    }
    out + rest
}

#[test]
fn painel_de_vidro_sempre_tem_desfoque() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let files: Vec<(String, String)> = std::fs::read_dir(&dir).unwrap().flatten()
        .map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "css"))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), strip_comments(&std::fs::read_to_string(&p).unwrap())))
        .collect();
    let app = &files.iter().find(|f| f.0 == "app.css").unwrap().1;
    let shared = shared(app);

    // Variável translúcida em qualquer tema conta como translúcida.
    let mut vars: HashMap<String, f32> = HashMap::new();
    for (_, css) in &files {
        for d in css.split([';', '{', '}']) {
            let Some((k, v)) = d.split_once(':') else { continue };
            if let (true, Some(a)) = (k.trim().starts_with("--"), alpha(v, &HashMap::new())) {
                let e = vars.entry(k.trim().to_string()).or_insert(a);
                *e = e.min(a);
            }
        }
    }

    let mut bad = vec![];
    for (file, css) in &files {
        for rule in css.split('}') {
            let Some((sel, body)) = rule.rsplit_once('{') else { continue };
            let sel = sel.rsplit(['{', ';']).next().unwrap().split_whitespace().collect::<Vec<_>>().join(" ");
            let floats = matches!(decl(body, "position"), Some("fixed" | "absolute"));
            let panel = decl(body, "border-radius").is_some() && (floats || decl(body, "box-shadow").is_some());
            let Some(a) = decl(body, "background").or(decl(body, "background-color")).and_then(|v| alpha(v, &vars)) else { continue };
            // Abaixo de 45% é película ou realce; de 97,5% para cima já é sólido.
            if !panel || !(0.45..0.975).contains(&a) { continue; }
            let ok = body.contains("backdrop-filter") || body.contains("--sem-blur") || sel.contains("::")
                || shared.iter().any(|s| sel.split(',').any(|p| p.trim() == s || p.trim().ends_with(&format!(" {s}"))));
            if !ok { bad.push(format!("  {file}: {sel}  (fundo {:.0}%)", a * 100.0)); }
        }
    }
    assert!(bad.is_empty(), "\nPainel translúcido sem desfoque. Use `.glass`, ou `backdrop-filter: blur(…)` na regra:\n{}\n", bad.join("\n"));
}

/// Na cópia de desenvolvimento os arquivos vêm do disco: um esquecido só faria falta na versão publicada.
#[test]
fn tudo_o_que_a_pagina_carrega_vai_embutido() {
    let (page, main) = (include_str!("../ui/index.html"), include_str!("main.rs"));
    let missing: Vec<&str> = page.split('"').filter(|x| (x.ends_with(".js") || x.ends_with(".css")) && !x.contains("//"))
        .filter(|f| !main.contains(&format!("\"{f}\" => include_bytes!"))).collect();
    assert!(missing.is_empty(), "faltam na versão publicada: {missing:?}");
}
