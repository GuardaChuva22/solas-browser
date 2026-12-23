use super::recall::{due_now, period, search, Ask};
use super::*;

fn base(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("solas_brain_{name}_{}_{}", std::process::id(), new_id("t")));
    std::fs::create_dir_all(p.join("convs")).unwrap();
    p
}
fn new<'a>(owner: &'a str, text: &'a str, replaces: &'a str) -> New<'a> {
    New { owner, text, category: "fact", importance: 3, pinned: false, tags: vec![], source: "agent", author: "Teste", trust: 3, origin: String::new(), due: String::new(), replaces }
}
fn never() -> AtomicBool { AtomicBool::new(false) }

#[test]
fn migra_o_json_antigo_sem_perder_nada() {
    let b = base("migra");
    let p = mirror(&b, "agent_1");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, r#"[{"id":"mem_a","category":"preference","content":"Gosta de respostas curtas","tags":["estilo"],"importance":5,"pinned":true,"source":"user","authorName":"Você","createdAt":10,"updatedAt":20}]"#).unwrap();
    let l = memories(&b, "agent_1");
    assert_eq!((l.len(), l[0].id.as_str(), l[0].pinned, l[0].importance, l[0].trust), (1, "mem_a", true, 5, 4));
    // Uma versão antiga do Solas ainda pode escrever no arquivo: entra sem duplicar.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&p, r#"[{"id":"mem_a","content":"Gosta de respostas curtas","createdAt":10,"updatedAt":20},{"id":"mem_b","content":"Mora em Minas Gerais desde sempre","createdAt":11,"updatedAt":21}]"#).unwrap();
    assert_eq!(memories(&b, "agent_1").len(), 2);
    // Esquecida não volta pelo arquivo.
    edit(&b, "agent_1", |l| l.retain(|m| m.id != "mem_b"));
    std::fs::write(&p, r#"[{"id":"mem_b","content":"Mora em Minas Gerais desde sempre","createdAt":11,"updatedAt":21}]"#).unwrap();
    assert_eq!(memories(&b, "agent_1").iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["mem_a"]);
    assert!(was_forgotten(&b, "agent_1", "mora em minas gerais desde sempre"));
}

#[test]
fn informacao_nova_encerra_a_antiga_e_da_para_voltar() {
    let b = base("tempo");
    let a = remember(&b, new("ag", "A Oliveira Real paga 2500 por mês", ""));
    let n = remember(&b, new("ag", "A Oliveira Real agora paga 3200 por mês desde dezembro", &a.id));
    assert_ne!(a.id, n.id);
    assert_eq!(memories(&b, "ag").iter().map(|m| m.id.clone()).collect::<Vec<_>>(), [n.id.clone()]);
    let h = history(&b, "ag");
    assert_eq!((h.len(), h[0].id.as_str(), h[0].next.as_str(), h[0].until > 0), (1, a.id.as_str(), n.id.as_str(), true));
    assert!(recall::source(&b, "ag", &n.id).contains("2500"));
    restore(&b, &a.id);
    assert_eq!(memories(&b, "ag").iter().map(|m| m.id.clone()).collect::<Vec<_>>(), [a.id.clone()]);
    // Apagar leva as versões antigas junto.
    edit(&b, "ag", |l| l.clear());
    assert!(history(&b, "ag").is_empty() && search(&b, &Ask { agent: "ag", text: "quanto paga a Oliveira Real", limit: 5, ..Default::default() }).is_empty());
}

#[test]
fn varios_processos_escrevem_sem_se_atropelar() {
    let b = base("trava");
    drop(open(&b).unwrap());
    std::thread::scope(|s| for t in 0..6 { let b = &b; s.spawn(move || for i in 0..8 { remember(b, new("ag", &format!("Anotação número {t}{i} sobre assunto {}", ["azul", "verde", "roxo", "preto", "claro", "forte"][t]), "")); }); });
    assert_eq!(memories(&b, "ag").len(), 48);
    let espelho: Vec<MemoryEntry> = load(&mirror(&b, "ag"));
    assert_eq!(espelho.len(), 48);
}

#[test]
fn banco_estragado_se_refaz_pelo_espelho() {
    let b = base("estrago");
    remember(&b, new("ag", "O deploy do site é sempre na sexta de manhã", ""));
    let p = dir(&b).join("brain.db");
    for e in ["db", "db-wal", "db-shm"] { let _ = std::fs::remove_file(dir(&b).join(format!("brain.{e}"))); }
    std::fs::write(&p, b"isto nao e um banco de dados, e lixo".repeat(200)).unwrap();
    // Outro processo abre do zero: aqui, uma pasta copiada faz esse papel.
    let c = base("estrago2");
    let _ = std::fs::remove_dir_all(&c);
    std::fs::create_dir_all(dir(&c)).unwrap();
    std::fs::create_dir_all(mirror(&c, "ag").parent().unwrap()).unwrap();
    std::fs::copy(&p, dir(&c).join("brain.db")).unwrap();
    std::fs::copy(mirror(&b, "ag"), mirror(&c, "ag")).unwrap();
    assert_eq!(memories(&c, "ag").len(), 1);
    assert!(std::fs::read_dir(dir(&c)).unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with("estragado-")));
}

fn conv(b: &Path, id: &str, agent: &str, title: &str, msgs: &[(&str, &str, u64)]) {
    let m: Vec<Value> = msgs.iter().enumerate().map(|(i, (r, c, t))| json!({ "id": format!("m{i}"), "role": r, "content": c, "ts": t })).collect();
    std::fs::write(b.join("convs").join(format!("{id}.json")), json!({ "id": id, "title": title, "agentId": agent, "model": "", "cwd": "", "createdAt": 1, "updatedAt": 2, "messages": m }).to_string()).unwrap();
}

#[test]
fn conversa_vira_lembranca_e_respeita_o_dono() {
    let b = base("conv");
    let t = now_secs() - 100;
    conv(&b, "conv_1", "", "Bermuda do Olheiro", &[("user", "quero o coturno militar no estande trinta e cinco da loja", t), ("assistant", "Coloquei o Coturno Militar no Stand 35, com a textura pronta: [pasta](https://drive.google.com/pasta35).", t + 1)]);
    conv(&b, "conv_2", "outro", "DM", &[("user", "segredo do outro agente: o coturno militar custa caro demais", t)]);
    assert_eq!(sync(&b, &never()).unwrap(), 3);
    assert_eq!(sync(&b, &never()).unwrap(), 0);
    let q = |scope| search(&b, &Ask { agent: "ag", text: "coturno militar no estande", scope, limit: 9, ..Default::default() });
    let h = q("");
    // O link que passou pela conversa volta inteiro.
    assert!(recall::source(&b, "ag", "conv_1/m1").contains("https://drive.google.com/pasta35"));
    assert!(h.iter().any(|h| h.id == "conv_1/m0") && h.iter().all(|h| h.conv != "conv_2"), "{:?}", h.iter().map(|h| &h.id).collect::<Vec<_>>());
    assert!(recall::source(&b, "ag", "conv_2/m0").contains("outro agente"));
    assert!(recall::source(&b, "ag", "conv_1/m1").contains("quero o coturno"));
    // Sem permissão, as conversas gerais ficam de fora.
    save(&b.join(CFG), &Config { chats: false, ..Default::default() });
    assert!(q("").is_empty() && q("chats").is_empty());
    save(&b.join(CFG), &Config::default());
    // Conversa apagada some do cérebro.
    std::fs::remove_file(b.join("convs/conv_1.json")).unwrap();
    sync(&b, &never()).unwrap();
    assert!(q("").is_empty());
    let n: i64 = open(&b).unwrap().query_row("SELECT (SELECT count(*) FROM chunk)-(SELECT count(*) FROM fts)", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn lembrar_sozinho_e_criterioso() {
    let b = base("auto");
    remember(&b, new("ag", "A Nicole aprova as artes da Oliveira Real no WhatsApp", ""));
    remember(&b, New { due: "2099-01-01".into(), ..new("ag", "Cobrar a Nicole sobre as artes da Oliveira Real", "") });
    let auto = |text: &str, conv: &str| search(&b, &Ask { agent: "ag", conv, text, auto: true, limit: 6, ..Default::default() });
    assert!(auto("oi tudo bem", "c").is_empty() && auto("valeu mano", "c").is_empty());
    let h = auto("quem aprova as artes da Oliveira Real mesmo?", "c");
    assert_eq!(h.len(), 1, "o lembrete ainda não venceu");
    // Só uma palavra em comum não basta sem o modelo de ordenação.
    assert!(auto("como se faz artes marciais em casa", "c").is_empty());
}

#[test]
fn a_teia_acha_o_que_a_palavra_nao_acha() {
    let b = base("teia");
    remember(&b, new("ag", "Quem cuida da Oliveira Real é a Nicole Prado", ""));
    let alvo = remember(&b, new("ag", "Contrato com Oliveira Real: 16 estáticos e 12 vídeos por mês", ""));
    for t in ["Prefere café sem açúcar pela manhã", "O carro fica na garagem do prédio", "Usa teclado mecânico barulhento"] { remember(&b, new("ag", t, "")); }
    let h = search(&b, &Ask { agent: "ag", text: "o que está combinado com a Nicole Prado", limit: 5, ..Default::default() });
    assert!(h.iter().any(|h| h.id == alvo.id), "{:?}", h.iter().map(|h| &h.text).collect::<Vec<_>>());
}

#[test]
fn acha_plural_e_acento() {
    let b = base("plural");
    remember(&b, new("ag", "O relatório de vendas sai toda sexta-feira", ""));
    remember(&b, new("ag", "Relatórios da Acme usam a planilha nova", ""));
    assert_eq!(search(&b, &Ask { agent: "ag", text: "relatorios", limit: 5, ..Default::default() }).len(), 2);
}

#[test]
fn aprende_com_o_que_ajudou() {
    let b = base("aprende");
    let boa = remember(&b, new("ag", "O link do Drive da Acme fica na pasta Criativos Dezembro", ""));
    let inutil = remember(&b, new("ag", "O Drive pessoal tem fotos de viagem antigas", ""));
    let db = open(&b).unwrap();
    for m in [&boa, &inutil] {
        db.execute("INSERT INTO recall(ts,agent,conv,msg,item,chunk,score) SELECT 1,'ag','c','r1',item,id,1 FROM chunk WHERE item=?1", [&m.id]).unwrap();
    }
    settle(&b, "r1", "cadê o link do drive", "Está na pasta Criativos Dezembro, da Acme.");
    let get = |id: &str| memories(&b, "ag").into_iter().find(|m| m.id == id).unwrap();
    assert!(get(&boa.id).wins >= 1.0 && get(&inutil.id).wins == 0.0 && get(&inutil.id).losses > 0.0);
    sleep::corrected(&b, "c", "não é isso, já falei que mudou");
    assert!(get(&boa.id).losses >= 1.0 && get(&inutil.id).losses < 0.5);
    assert_eq!(recall::turns(&b, "c")["r1"].as_array().unwrap().len(), 2);
}

#[test]
fn segredo_nao_entra() {
    for (t, some) in [("minha senha: abacate123 ok", "abacate123"), ("usa o token=ghp_abcdefghij0123456789xyz", "ghp_"), ("chave sk-ant-REDACTED", "abc123"),
        ("cartão 4111 1111 1111 1111 e 4111-1111-1111-1111", "4111-1111"), ("Authorization: Bearer abcdef987654", "abcdef")] {
        assert!(!hide_secrets(t).contains(some), "{t} → {}", hide_secrets(t));
    }
    for t in ["a senha do cofre é difícil de lembrar", "canal 1503457295328350370 do Discord", "https://drive.google.com/drive/folders/1Cxor7QfubUQOyHIJakox7iaASOTQJvk4", "commit f1dbd31"] { assert_eq!(hide_secrets(t), t); }
}

#[test]
fn limpa_e_corta_sem_quebrar_acento() {
    assert_eq!(plain("veja ![prévia R06](C:\\a b\\x.jpg) e [o guia](https://x.y/z) já"), "veja prévia R06 e o guia já");
    assert_eq!(plain("lista[0](1) e [ solto"), "lista0 e [ solto");
    let t = "ação é útil. ".repeat(400);
    let p = split(&t);
    assert!(p.len() > 4 && p.iter().all(|x| x.chars().count() <= 1350));
    assert_eq!(p.concat().replace(' ', "").len(), t.replace(' ', "").len());
    assert_eq!(names("Hoje falei com a Nicole Prado sobre a Oliveira Real. Depois saí."), ["Nicole Prado", "Oliveira Real"]);
}

#[test]
fn entende_datas() {
    let off = u64::from(crate::ai::scheduler::local_utc_offset_secs().unsigned_abs());
    // Quarta, 23/12/2026, 12:00 no fuso daqui.
    let now = 1_798_027_200 + if crate::ai::scheduler::local_utc_offset_secs() < 0 { off } else { 0 } - if crate::ai::scheduler::local_utc_offset_secs() > 0 { off } else { 0 };
    let d = |t: &str| period(t, now).map(|(a, b)| { let l = |x: u64| (x as i64 + i64::from(crate::ai::scheduler::local_utc_offset_secs())) / 86400 - 20_810; (l(a), l(b)) });
    let hoje = d("o que rolou hoje").unwrap().0;
    assert_eq!(d("o que fizemos ontem?"), Some((hoje - 1, hoje)));
    assert_eq!(d("na semana passada"), Some((hoje - 9, hoje - 2)));
    assert_eq!(d("em novembro a gente fechou"), Some((hoje - 52, hoje - 22)));
    assert_eq!(d("dia 12/12 teve reunião"), Some((hoje - 11, hoje - 10)));
    assert!(d("há 3 dias").is_some_and(|(a, b)| a <= hoje - 3 && b > hoje - 3));
    assert_eq!(d("aumenta em 10 por cento"), None);
    assert_eq!((due_now("2026-12-23 08:00", now), due_now("2026-12-24", now), due_now("quando falar da Nicole", now)), (Some(true), Some(false), None));
}

/// Prova de verdade, com as conversas reais e os modelos: `SOLAS_BRAIN_LAB=<pasta>` com `ai/` e `qs.json`.
/// Faz o papel da janela principal por um minuto e meio, para testar um `--mcp-hub` de verdade contra ela.
#[test]
#[ignore = "precisa de SOLAS_BRAIN_LAB"]
fn dono() {
    let b = PathBuf::from(std::env::var("SOLAS_BRAIN_LAB").expect("SOLAS_BRAIN_LAB")).join("ai");
    engine::own(&b);
    let t = std::time::Instant::now();
    while t.elapsed().as_secs() < 90 && !b.join("fim").exists() { engine::tick(&b); std::thread::sleep(std::time::Duration::from_millis(250)); }
    engine::stop_all(&b);
}

#[test]
#[ignore]
fn laboratorio() {
    let lab = PathBuf::from(std::env::var("SOLAS_BRAIN_LAB").expect("SOLAS_BRAIN_LAB"));
    let b = lab.join("ai");
    engine::own(&b);
    assert!(engine::installed(&b));
    let t = std::time::Instant::now();
    let n = sync(&b, &never()).unwrap();
    println!("leitura: {n} mensagens em {:.1}s", t.elapsed().as_secs_f32());
    let t = std::time::Instant::now();
    let n = embed_pending(&b, &never(), usize::MAX);
    println!("vetores: {n} trechos em {:.1}s", t.elapsed().as_secs_f32());
    let qs: Vec<(String, String)> = load(&lab.join("qs.json"));
    let none: Vec<String> = load(&lab.join("nada.json"));
    for auto in [false, true] {
        let (mut at, mut ms, mut size) = (Vec::new(), Vec::new(), Vec::new());
        for (id, q) in &qs {
            let t = std::time::Instant::now();
            let h = search(&b, &Ask { agent: "ag", text: q, auto, limit: if auto { 6 } else { 10 }, ..Default::default() });
            ms.push(t.elapsed().as_millis());
            size.push(h.iter().map(|h| h.text.chars().count()).sum::<usize>());
            at.push(h.iter().position(|h| h.id == *id));
            if !auto { recall::DUMP.with(|d| { let d = d.borrow(); let i = d.iter().position(|x| x.0 == *id); if at.last().unwrap().is_none_or(|r| r > 4) { println!("  perdeu: bruto {:?} nota {:.1} | 1º {:.1} | final {:?} | {q}", i, i.map_or(f32::NAN, |i| d[i].2), d.first().map_or(0.0, |x| x.2), at.last().unwrap()); } }); }
        }
        let r = |k: usize| at.iter().filter(|a| a.is_some_and(|a| a < k)).count() as f32 / qs.len() as f32;
        ms.sort_unstable();
        println!("auto={auto}: top1 {:.2} top5 {:.2} top10 {:.2} | mediana {} ms, p95 {} ms | {} caracteres em média", r(1), r(5), r(10), ms[ms.len() / 2], ms[ms.len() * 95 / 100], size.iter().sum::<usize>() / size.len());
        if auto {
            let noise: Vec<(usize, &String)> = none.iter().map(|q| (search(&b, &Ask { agent: "ag", text: q, auto, limit: 6, ..Default::default() }).len(), q)).collect();
            println!("ruído: {} de {} mensagens sem relação trouxeram algo: {:?}", noise.iter().filter(|n| n.0 > 0).count(), none.len(), noise.iter().filter(|n| n.0 > 0).collect::<Vec<_>>());
        }
    }
    engine::stop_all(&b);
}

/// O outro lado do `dono`: o mesmo servidor MCP que cada agente abre, num processo próprio.
#[test]
#[ignore = "precisa de SOLAS_BRAIN_LAB"]
fn hub_do_agente() {
    let b = PathBuf::from(std::env::var("SOLAS_BRAIN_LAB").expect("SOLAS_BRAIN_LAB")).join("ai");
    crate::ai::mcp::run_mcp_hub_stdio(&b, Some("ag"), Some("claude"), None, false);
}

/// Baixa e confere o motor inteiro numa pasta vazia, como o botão "Ativar" faz.
#[test]
#[ignore = "baixa 332 MB; precisa de SOLAS_BRAIN_INSTALL"]
fn instala_de_verdade() {
    let b = PathBuf::from(std::env::var("SOLAS_BRAIN_INSTALL").expect("SOLAS_BRAIN_INSTALL"));
    let t = std::time::Instant::now();
    let last = std::cell::RefCell::new(String::new());
    engine::install(&b, &|label, _| if *last.borrow() != label { println!("{:.0}s {label}", t.elapsed().as_secs_f32()); *last.borrow_mut() = label.into(); }).unwrap();
    assert!(engine::installed(&b));
    engine::own(&b);
    let v = engine::embed(&b, &["pão doce".into(), "sobremesa".into(), "placa de vídeo".into()]).unwrap();
    engine::stop_all(&b);
    let near = |x: &[u8], y: &[u8]| x.iter().zip(y).map(|(p, q)| (*p as i8 as i32) * (*q as i8 as i32)).sum::<i32>();
    println!("pronto em {:.0}s", t.elapsed().as_secs_f32());
    assert!(near(&v[0], &v[1]) > near(&v[0], &v[2]));
}
