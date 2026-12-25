use super::*;

struct Tmp(PathBuf);
impl Drop for Tmp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn tmp(n: &str) -> Tmp {
    let p = std::env::temp_dir().join(format!("solas_docs_{n}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    Tmp(p)
}
fn note(b: &Path, title: &str, body: &str) -> Doc { create(b, &New { kind: "doc", title, body, author: USER, ..Default::default() }, None).unwrap() }
fn revs(b: &Path, id: &str) -> Vec<(i64, String, String)> {
    open(b).unwrap().prepare("SELECT rev,author,body FROM ver WHERE doc=?1 ORDER BY rev").unwrap().query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().flatten().collect()
}

#[test]
fn junta_edicoes_que_nao_se_cruzam() {
    let o = "um\ndois\ntrês\nquatro\ncinco";
    assert_eq!(merge(o, "UM\ndois\ntrês\nquatro\ncinco", "um\ndois\ntrês\nquatro\ncinco\nseis").unwrap(), "UM\ndois\ntrês\nquatro\ncinco\nseis");
    assert_eq!(merge(o, "um\ndois\nquatro\ncinco", "zero\num\ndois\ntrês\nquatro\ncinco").unwrap(), "zero\num\ndois\nquatro\ncinco");
    // A mesma linha mudou dos dois lados: ninguém adivinha.
    assert!(merge(o, "um\nDOIS\ntrês\nquatro\ncinco", "um\ndoiz\ntrês\nquatro\ncinco").is_none());
    assert_eq!(merge("a\nb", "a\nb\nmeu", "a\nb\ndele").unwrap(), "a\nb\nmeu\ndele");
    assert_eq!(merge("", "x", "").unwrap(), "x");
    assert_eq!(merge("a\na\na", "a\na", "a\na\na\na"), merge("a\na\na", "a\na", "a\na\na\na"));
}

#[test]
fn usuario_e_agente_editam_juntos_sem_perder_nada() {
    let t = tmp("juntos");
    let b = &t.0;
    let d = note(b, "Plano", "# Plano\n\nPreço: 10\n\nPrazo: sexta");
    // O agente mexe enquanto o usuário tem a versão 1 na tela.
    let (msg, err) = call(b, "ag1", &json!({ "action": "edit", "id": d.id, "find": "sexta", "replace": "segunda" }));
    assert!(!err, "{msg}");
    call(b, "ag1", &json!({ "action": "edit", "id": d.id, "append": "Feito pelo agente." }));
    let w = write(b, &d.id, USER, Some(1), |c| Ok((c.title.clone(), "# Plano\n\nPreço: 25\n\nPrazo: sexta".into()))).unwrap();
    assert!(w.merged && !w.clash);
    assert_eq!(w.doc.body, "# Plano\n\nPreço: 25\n\nPrazo: segunda\n\nFeito pelo agente.");
    // Na mesma linha, vale o usuário e a do agente continua no histórico.
    let seen = w.doc.rev;
    call(b, "ag1", &json!({ "action": "edit", "id": d.id, "find": "Preço: 25", "replace": "Preço: 30" }));
    let w = write(b, &d.id, USER, Some(seen), |c| Ok((c.title.clone(), w.doc.body.replace("25", "40")))).unwrap();
    assert!(w.clash && w.doc.body.contains("Preço: 40"));
    assert!(revs(b, &d.id).iter().any(|v| v.1 == "ag1" && v.2.contains("Preço: 30")));
}

#[test]
fn digitacao_seguida_vira_uma_versao() {
    let t = tmp("versoes");
    let d = note(&t.0, "", "Primeira linha que vira título\nresto");
    assert_eq!(d.title, "Primeira linha que vira título");
    for i in 0..12 { let r = get(&t.0, &d.id).unwrap().rev; write(&t.0, &d.id, USER, Some(r), |c| Ok((c.title.clone(), format!("texto {i}")))).unwrap(); }
    let v = revs(&t.0, &d.id);
    assert_eq!((v.len(), v[1].2.as_str()), (2, "texto 11"));
    assert_eq!(get(&t.0, &d.id).unwrap().rev, 13);
    // Gravação atrasada do próprio usuário não é conflito com ninguém.
    let w = write(&t.0, &d.id, USER, Some(12), |c| Ok((c.title.clone(), "final".into()))).unwrap();
    assert!(!w.clash && w.doc.body == "final");
}

#[test]
fn cada_agente_so_ve_o_que_foi_liberado() {
    let t = tmp("quemve");
    let b = &t.0;
    let d = note(b, "Contrato da Marina", "Cláusula de rescisão em trinta dias.");
    assert!(sees(&d, "ag1") && sees(&d, ""));
    set(b, &d.id, "agents", &",ag2,");
    let d = get(b, &d.id).unwrap();
    assert!(sees(&d, "ag2") && !sees(&d, "ag1") && !sees(&d, "") && !sees(&d, "g2"));
    assert!(call(b, "ag1", &json!({ "action": "read", "id": d.id })).1);
    assert!(cited(b, "ag1", &format!("veja [x](doc:{})", d.id)).is_empty());
    assert!(cited(b, "ag2", &format!("veja [x](doc:{})", d.id)).contains("rescisão"));
    let find = |a: &str| !brain::search_for(b, a, "cláusula de rescisão do contrato", "docs").is_empty();
    assert!(find("ag2") && !find("ag1"));
    set(b, &d.id, "agents", &PRIVATE);
    assert!(!find("ag2") && !brain::search_all(b, "cláusula de rescisão", "docs", 5).is_empty());
    // Na lixeira ninguém lembra; de volta, todos lembram.
    set(b, &d.id, "gone", &1i64);
    assert!(brain::search_all(b, "cláusula de rescisão", "docs", 5).is_empty());
    set(b, &d.id, "gone", &0i64);
    set(b, &d.id, "agents", &"");
    assert!(find("ag1"));
    purge(b, &d.id);
    assert!(get(b, &d.id).is_none() && !find("ag1"));
}

#[test]
fn segredo_nao_chega_ao_agente_nem_some_do_dono() {
    let t = tmp("segredo");
    let b = &t.0;
    let d = note(b, "Acessos", "Site do cliente\nsenha: Abacaxi99\nfim");
    let (r, _) = call(b, "ag1", &json!({ "action": "read", "id": d.id }));
    assert!(r.contains("[oculto]") && !r.contains("Abacaxi99"));
    assert!(call(b, "ag1", &json!({ "action": "edit", "id": d.id, "body": "novo" })).1);
    assert!(!call(b, "ag1", &json!({ "action": "edit", "id": d.id, "find": "fim", "replace": "FIM" })).1);
    assert!(get(b, &d.id).unwrap().body.contains("Abacaxi99"));
    assert!(brain::search_all(b, "Abacaxi99", "docs", 5).iter().all(|h| !h["text"].as_str().unwrap_or("").contains("Abacaxi99")));
    assert!(private_site("https://app.nubank.com.br/x") && private_site("https://internetbanking.caixa.gov.br") && !private_site("https://pt.wikipedia.org/wiki/Padaria"));
}

#[test]
fn ferramenta_cria_e_protege() {
    let t = tmp("ferramenta");
    let b = &t.0;
    let (r, e) = call(b, "ag1", &json!({ "action": "create", "title": "Página", "kind": "page", "body": "<html><head><title>x</title></head><body><h1>Oi &amp; tchau</h1><script>var a='<b>';</script></body></html>", "onlyMe": true }));
    assert!(!e && r.contains("](doc:doc_"), "{r}");
    let id = r.split("(doc:").nth(1).unwrap().trim_end_matches(')').to_string();
    assert_eq!(card(&get(b, &id).unwrap())["excerpt"], "Oi & tchau");
    assert!(call(b, "ag2", &json!({ "action": "delete", "id": id })).1);
    let d = note(b, "Do usuário", "x repetido x");
    assert!(call(b, "ag1", &json!({ "action": "delete", "id": d.id })).1);
    assert!(call(b, "ag1", &json!({ "action": "edit", "id": d.id, "find": "x", "replace": "y" })).0.contains("2 vezes"));
    assert!(!call(b, "ag1", &json!({ "action": "delete", "id": id })).1);
    assert!(call(b, "ag1", &json!({ "action": "list" })).0.contains("Do usuário"));
}

#[test]
fn le_office_html_e_cores() {
    let t = tmp("ler");
    // ZIP mínimo sem compressão, igual ao que o Word grava por dentro.
    let (name, data) = ("word/document.xml", "<w:p><w:r><w:t>Orçamento da padaria</w:t></w:r></w:p><w:p><w:t>Total &amp; prazo</w:t></w:p>");
    let mut z = Vec::new();
    let head = |sig: &[u8], central: bool| {
        let mut h = sig.to_vec();
        if central { h.extend([20, 0]); }
        h.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        h.extend((data.len() as u32).to_le_bytes()); h.extend((data.len() as u32).to_le_bytes());
        h.extend((name.len() as u16).to_le_bytes()); h.extend([0, 0]);
        if central { h.extend([0u8; 14]); }
        h.extend(name.as_bytes());
        h
    };
    z.extend(head(b"PK\x03\x04", false)); z.extend(data.as_bytes());
    let at = z.len() as u32;
    let c = head(b"PK\x01\x02", true);
    z.extend(&c);
    z.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0"); z.extend((c.len() as u32).to_le_bytes()); z.extend(at.to_le_bytes()); z.extend([0, 0]);
    let p = t.0.join("a.docx");
    std::fs::write(&p, z).unwrap();
    assert_eq!(extract::text(&p).split_whitespace().collect::<Vec<_>>().join(" "), "Orçamento da padaria Total & prazo");
    let px: Vec<u8> = (0..100).flat_map(|i| if i < 60 { [20, 40, 160, 255] } else { [250, 250, 250, 255] }).collect();
    assert_eq!(extract::describe_colors(&px), "Cores: azul, branco. Fundo escuro.");
    std::fs::write(t.0.join("b.csv"), "a;b\n1;2").unwrap();
    assert_eq!(import(&t.0, &t.0.join("b.csv"), "", "", "", USER, "").unwrap().kind, "table");
    assert!(import(&t.0, &t.0.join("nao_existe.txt"), "", "", "", USER, "").is_err());
}

/// Lê de verdade com o Windows: SOLAS_OCR aponta para uma imagem ou PDF.
#[test]
#[ignore = "precisa de SOLAS_OCR"]
fn windows_le_imagem_e_pdf() {
    for p in std::env::var("SOLAS_OCR").unwrap().split(';') {
        let t = std::time::Instant::now();
        let s = extract::text(Path::new(p));
        println!("== {p} em {} ms\n{}", t.elapsed().as_millis(), truncate_str(&s, 500));
        assert!(!s.trim().is_empty());
    }
}

#[test]
fn backup_leva_documentos_e_junta_sem_repetir() {
    let (a, b) = (tmp("bk-a"), tmp("bk-b"));
    let snap = a.0.join("foto.db");
    assert!(!snapshot(&b.0, &snap).unwrap(), "sem documentos não há foto");
    let d = note(&a.0, "Contrato", "linha um");
    note(&b.0, "Daqui", "fica");
    assert!(snapshot(&a.0, &snap).unwrap());
    assert_eq!(absorb(&b.0, &snap).unwrap(), 1);
    assert_eq!(absorb(&b.0, &snap).unwrap(), 0);
    assert_eq!(get(&b.0, &d.id).unwrap().body, d.body);
    assert_eq!(all(&b.0, "gone=0").len(), 2);
}
