/* Runtime de página do ByteLandTechnology/flow-mcp v2.11.1 (commit main 2026-12-09),
 * licença MIT (veja LICENSE-flow-mcp). Gerado com: esbuild ts/index.ts --bundle --format=iife
 * --platform=browser --target=es2022 --charset=utf8. Patch Solas: fetchMedia (removido no upstream) reinjetado. */
"use strict";
(() => {
  // ts/frontend_nov29.ts
  var NOVEMBER_29_STORE = {
    storeClass: "LQ",
    lifecycle: "wa",
    destroyed: "Qa",
    projectId: "oa",
    tilesService: "ma",
    queryClient: "Wa",
    dispatcher: "IH",
    rows: "yb",
    tileQuery: "mc",
    mutator: "Md",
    errorStream: "ta",
    componentSlots: ["ha", "la", "ka", "na", "Hg", "OR"],
    lContextView: "lq",
    scene: { clips: "Pc", history: "Xg" },
    mutations: {
      tileId: "ud",
      tileChange: "hg",
      sceneWorkflows: "Fg",
      sceneCollection: "xc",
      sceneCreated: "Kbb",
      sceneId: "yc",
      trimStart: "vg",
      trimEnd: "tg"
    }
  };
  var NOVEMBER_29_SNAPSHOT = {
    tile: { trashed: "wb", parentCollection: "xc" },
    trim: { mediaStart: "Kc", mediaEnd: "Oc", clipStart: "cj", clipEnd: "Si", clipDuration: "uc" },
    media: {
      container: "Mb",
      url: "hc",
      status: "Yc",
      error: "Of",
      dimensions: "Gc",
      duration: "Qf",
      date: "Yb",
      uploaded: "Ln",
      uploadSource: "GG"
    },
    character: {
      entity: "Rc",
      looks: "Wg",
      previewMediaId: "Gd",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "uI", total: "Tt", query: "query", balanceMethod: "nU" }
  };
  var NOVEMBER_29_COLLECTION = {
    tileId: "ud",
    tileChange: "hg",
    moveTarget: "Ok",
    moveTiles: "yb",
    deleteCollections: "Xu"
  };
  var NOVEMBER_29_TRASH = {
    entries: "Tv",
    tile: "Ha",
    trashed: "wb",
    date: "Zb",
    destination: "Bm",
    sceneWorkflows: "Fg"
  };
  var NOVEMBER_29_BIO = { tileId: "ud", tileChange: "hg", notes: "mz" };
  var NOVEMBER_29_CREATE = {
    lifecycle: "wa",
    destroyed: "Qa",
    entityKinds: ["wO"],
    collections: ["tb"],
    completions: ["Be"],
    created: ["zJ"]
  };
  var NOVEMBER_29_PREVIEW = {
    lifecycle: "wa",
    destroyed: "Qa",
    upload: "sY",
    marker: "Ofa",
    portrait: "ka",
    body: "ma",
    source: "MDa",
    busy: "IC",
    footerBusy: "Qh",
    pickerAssets: "ka",
    pickerSelect: "Yga"
  };
  var NOVEMBER_29_VOICE = {
    lifecycle: "wa",
    destroyed: "Qa",
    voiceMap: "m2",
    selectedVoice: "D6",
    selectedRecord: "Mya",
    changeEmitter: "bia",
    emptyMap: false
  };
  var NOVEMBER_29_VOICE_CONFIRMATION = {
    editor: "Gv",
    entityQuery: "ma",
    savedVoice: "yrb",
    selectedVoice: "D6",
    previewSaved: "RM",
    pickerSelection: "yo"
  };

  // ts/frontend_nov29_agent.ts
  var NOVEMBER_29_AGENT = {
    page: "Kv",
    transport: "na",
    injector: "ob",
    composer: "f3",
    canSend: "Bb",
    permissions: "J1",
    questions: "K1",
    project: "oa",
    lifecycle: "wa",
    destroyed: "Qa",
    exports: {
      allocate: "UP",
      init: "IUb",
      sessionList: "HUb",
      readSession: "SUb",
      resume: "UUb",
      rows: "yR",
      metadata: "AR",
      string: "p",
      turnType: "sSb",
      turns: "Iw",
      decode: "$Rb",
      hydrate: "ZSb",
      reply: "kNc",
      permission: "fRc",
      plan: "WPc",
      newEnvelope: "w1",
      setContent: "FR",
      mutable: "sr",
      finish: "ur",
      newContent: "is",
      setParts: "hs",
      newPart: "bs",
      setText: "as",
      errors: "uG",
      legacyDecision: "eRc",
      clearLegacyRequest: "QPb",
      oneOf: "Tr",
      toolEventType: "DR",
      toolEventGroup: "sR",
      toolResultType: "tR",
      resultItems: "rR",
      structFields: "ny",
      valueString: "qR"
    },
    wire: {
      methods: {
        stop: "jw",
        deleteSession: "kO",
        renameSession: "e6",
        clearSession: "kO",
        permissions: "Na",
        answer: "JC"
      },
      send: { ua: "oa", Oe: "lf", Gn: "Do", hi: "Oi", Aq: "rq" },
      hydrate: { BF: "KH", hka: "hpa", xe: "Le" },
      resume: { ua: "oa", BF: "KH", TM: "MP" },
      formatTurn: { XJ: "IM", yc: "Hc" },
      permissionRequest: { Ig: "Nf" },
      planRequest: { ua: "oa", VE: "gz", hi: "Oi" },
      planChoice: { aja: "Zna" },
      questionRequest: { Ig: "Nf", Qj: "lk", hi: "Oi" },
      answer: { fk: "yl", VN: "NQ", HY: "t1" },
      session: { Vh: "Bi", xe: "Le" },
      turn: { Yu: "Pu", Tf: "ig" },
      stream: { Oh: "mh", Bx: "Vl" },
      user: { Gh: "fi", Uy: "BA" },
      character: { Nc: "vc" },
      reply: { Oh: "mh", ci: "Mi", jna: "xsa" },
      permissionCard: { Vz: "KB", Ls: "Ps" },
      permissionSummary: { qsa: "gya", joa: "Bta", loa: "Dta" },
      questionCard: { Qm: "Sn", Qj: "lk", Ls: "Ps" },
      question: { fk: "yl", dt: "dr", cj: "vj" },
      option: { zq: "Xq", recommended: "lda" },
      planBlock: "nz",
      plan: { XDa: "RKa", FOa: "Swa" },
      errors: { IC: "lC" }
    }
  };

  // ts/frontend_nov29_settings.ts
  var NOVEMBER_29_AGENT_SETTINGS = {
    queryClient: "Wa",
    requestClient: "ha",
    exports: {
      projectService: "ZP",
      projectKey: "sO",
      modelService: "OJ",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "uI",
      locale: "mh",
      modelOptions: "xS",
      defaultModel: "tS",
      selectModel: "o9b",
      aspectLabels: "DG",
      videoAspects: "kZb",
      imageAspect: "m9b",
      videoAspect: "n9b",
      request: "TA",
      settings: "YL",
      mask: "xr",
      card: "GO",
      rpc: "dz",
      updateMethod: "-",
      finish: "ac",
      message: "gl",
      maskPaths: "vr",
      string: "ds",
      strings: "Ww",
      enumValue: "bv",
      integer: "Sw",
      boolean: "wu",
      setCards: "L$b",
      setMemoryEnabled: "K$b"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "gv",
      updateMethod: {
        values: { Va: "Kcr7Ub", lb: false },
        exports: { Za: "UA", nb: "TA" },
        marker: "Sy"
      }
    },
    wire: {
      metadata: "lo",
      encode: "Eb",
      methods: {
        NL: "DO",
        PH: "jK",
        QH: "kK",
        rR: "tU",
        sR: "uU",
        Pg: "rh",
        bz: "GA",
        QY: "I1",
        ZY: "Q1",
        YN: "QQ",
        cO: "TQ",
        ML: "CO",
        Ww: "Cy",
        xl: "um",
        Vl: "Um",
        mB: "jD",
        KH: "cK",
        MH: "gK"
      },
      groups: "Rf",
      imageModels: "KA",
      videoModels: "Jm",
      tierDefaults: "Fz",
      families: "ww",
      usages: "Gm",
      modelId: "Xe",
      preferredModel: "oga"
    }
  };

  // ts/frontend_nov29_upload.ts
  var NOVEMBER_29_ATTACHMENTS = {
    store: "Hg",
    tiles: "la",
    tileQuery: "mc",
    dispatcher: "Je",
    injector: "ob",
    consent: "IT",
    exports: {
      reference: "vS",
      message: "nLc",
      text: "SK",
      id: "UP",
      validateFiles: "AT",
      isVideo: "xT",
      mimeType: "F0b",
      imageSize: "wT",
      videoInfo: "M0b",
      confirmUpload: "HT"
    },
    fields: {
      character: "vc",
      text: "Mc",
      references: "rc",
      accepted: "gC",
      errors: "Er",
      duration: "Zu",
      workflow: "wf",
      media: "Sh",
      file: "vo",
      date: "Yb",
      dimensions: "Gc",
      completion: "vn",
      project: "oa"
    }
  };
  var NOVEMBER_29_PAGE = {
    page: "Kv",
    lifecycle: "wa",
    destroyed: "Qa",
    project: "oa"
  };

  // ts/frontend_dec01.ts
  var DECEMBER_01_STORE = {
    storeClass: "tQ",
    lifecycle: "wa",
    destroyed: "Qa",
    projectId: "oa",
    tilesService: "ma",
    queryClient: "Wa",
    dispatcher: "nI",
    rows: "yb",
    tileQuery: "vc",
    mutator: "Rd",
    errorStream: "ta",
    componentSlots: ["ha", "la", "ka", "na", "Pg", "HS"],
    lContextView: "Dq",
    scene: { clips: "Qc", history: "kh" },
    mutations: {
      tileId: "vd",
      tileChange: "xg",
      sceneWorkflows: "Ng",
      sceneCollection: "yc",
      sceneCreated: "qeb",
      sceneId: "zc",
      trimStart: "Dg",
      trimEnd: "Bg"
    }
  };
  var DECEMBER_01_SNAPSHOT = {
    tile: { trashed: "wb", parentCollection: "yc" },
    trim: { mediaStart: "Kc", mediaEnd: "Pc", clipStart: "hj", clipEnd: "Yi", clipDuration: "wc" },
    media: {
      container: "Mb",
      url: "hc",
      status: "jd",
      error: "Yf",
      dimensions: "Jc",
      duration: "eg",
      date: "Xb",
      uploaded: "eo",
      uploadSource: "lH"
    },
    character: {
      entity: "Rc",
      looks: "jh",
      previewMediaId: "Hd",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "ZI", total: "nu", query: "query", balanceMethod: "hV" }
  };
  var DECEMBER_01_COLLECTION = {
    tileId: "vd",
    tileChange: "xg",
    moveTarget: "Yk",
    moveTiles: "yb",
    deleteCollections: "uv"
  };
  var DECEMBER_01_TRASH = {
    entries: "Yu",
    tile: "Ha",
    trashed: "wb",
    date: "Zb",
    destination: "Mm",
    sceneWorkflows: "Ng"
  };
  var DECEMBER_01_BIO = { tileId: "vd", tileChange: "xg", notes: "Rz" };
  var DECEMBER_01_CREATE = {
    lifecycle: "wa",
    destroyed: "Qa",
    entityKinds: ["lP"],
    collections: ["nb"],
    completions: ["He"],
    created: ["hK"]
  };
  var DECEMBER_01_PREVIEW = {
    lifecycle: "wa",
    destroyed: "Qa",
    upload: "oZ",
    marker: "hha",
    portrait: "ka",
    body: "ma",
    source: "OFa",
    busy: "pD",
    footerBusy: "Yh",
    pickerAssets: "ka",
    pickerSelect: "uia"
  };
  var DECEMBER_01_VOICE = {
    lifecycle: "wa",
    destroyed: "Qa",
    voiceMap: "u3",
    selectedVoice: "M7",
    selectedRecord: "LAa",
    changeEmitter: "Cja",
    emptyMap: false
  };
  var DECEMBER_01_VOICE_CONFIRMATION = {
    editor: "Xv",
    entityQuery: "ma",
    savedVoice: "wub",
    selectedVoice: "M7",
    previewSaved: "IN",
    pickerSelection: "Qo"
  };

  // ts/frontend_dec02.ts
  var DECEMBER_02_STORE = {
    storeClass: "$P",
    lifecycle: "ya",
    destroyed: "Pa",
    projectId: "oa",
    tilesService: "la",
    queryClient: "tb",
    dispatcher: "SI",
    rows: "yb",
    tileQuery: "rc",
    mutator: "xd",
    errorStream: "na",
    componentSlots: ["ha", "la", "ka", "na", "Ug", "xT"],
    lContextView: "Rq",
    scene: { clips: "Qc", history: "rh" },
    mutations: {
      tileId: "wd",
      tileChange: "vg",
      sceneWorkflows: "Sg",
      sceneCollection: "Ec",
      sceneCreated: "wgb",
      sceneId: "vc",
      trimStart: "Jg",
      trimEnd: "Hg"
    }
  };
  var DECEMBER_02_SNAPSHOT = {
    tile: { trashed: "wb", parentCollection: "Ec" },
    trim: { mediaStart: "Lc", mediaEnd: "Pc", clipStart: "nj", clipEnd: "fj", clipDuration: "Bc" },
    media: {
      container: "Ob",
      url: "nc",
      status: "ld",
      error: "kg",
      dimensions: "Jc",
      duration: "mg",
      date: "Vb",
      uploaded: "xo",
      uploadSource: "QH"
    },
    character: {
      entity: "Sc",
      looks: "oh",
      previewMediaId: "Kd",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "AJ", total: "xu", query: "query", balanceMethod: "eW" }
  };
  var DECEMBER_02_COLLECTION = {
    tileId: "wd",
    tileChange: "vg",
    moveTarget: "jl",
    moveTiles: "yb",
    deleteCollections: "Gv"
  };
  var DECEMBER_02_TRASH = {
    entries: "pv",
    tile: "Ha",
    trashed: "wb",
    date: "Yb",
    destination: "bn",
    sceneWorkflows: "Sg"
  };
  var DECEMBER_02_BIO = { tileId: "wd", tileChange: "vg", notes: "vA" };
  var DECEMBER_02_CREATE = {
    lifecycle: "ya",
    destroyed: "Pa",
    entityKinds: ["OP"],
    collections: ["nb"],
    completions: ["Le"],
    created: ["eV"]
  };
  var DECEMBER_02_PREVIEW = {
    lifecycle: "ya",
    destroyed: "Pa",
    upload: "m_",
    marker: "Bia",
    portrait: "ka",
    body: "ma",
    source: "yHa",
    busy: "fE",
    footerBusy: "Oh",
    pickerAssets: "ka",
    pickerSelect: "Mja"
  };
  var DECEMBER_02_VOICE = {
    lifecycle: "ya",
    destroyed: "Pa",
    voiceMap: "C4",
    selectedVoice: "Z8",
    selectedRecord: "xCa",
    changeEmitter: "Yka",
    emptyMap: false
  };
  var DECEMBER_02_VOICE_CONFIRMATION = {
    editor: "pw",
    entityQuery: "ma",
    savedVoice: "Swb",
    selectedVoice: "Z8",
    previewSaved: "iO",
    pickerSelection: "fp"
  };

  // ts/frontend_dec02_agent.ts
  var DECEMBER_02_AGENT = {
    page: "tw",
    transport: "na",
    injector: "rb",
    composer: "V2",
    canSend: "Ab",
    permissions: "u1",
    questions: "w1",
    project: "oa",
    lifecycle: "ya",
    destroyed: "Pa",
    exports: {
      allocate: "VO",
      init: "z_b",
      sessionList: "x_b",
      readSession: "y_b",
      resume: "O_b",
      rows: "aR",
      metadata: "cR",
      string: "p",
      turnType: "mR",
      turns: "px",
      decode: "ZXb",
      hydrate: "RYb",
      reply: "dWc",
      permission: "ZZc",
      plan: "MYc",
      newEnvelope: "h1",
      setContent: "iR",
      mutable: "Y",
      finish: "Wr",
      newContent: "Ps",
      setParts: "Os",
      newPart: "Is",
      setText: "Hs",
      errors: "uH",
      legacyDecision: "YZc",
      clearLegacyRequest: "CVb",
      oneOf: "ws",
      toolEventType: "fR",
      toolEventGroup: "VQ",
      toolResultType: "WQ",
      resultItems: "UQ",
      structFields: "Qz",
      valueString: "TQ"
    },
    wire: {
      methods: {
        stop: "jx",
        deleteSession: "AP",
        renameSession: "y8",
        clearSession: "AP",
        permissions: "Na",
        answer: "hE"
      },
      send: { Fb: "Eb", ua: "oa", Oe: "kf", Gn: "lp", hi: "Kg", Aq: "Xq" },
      hydrate: { BF: "UI", hka: "usa", xe: "Ke" },
      resume: { Fb: "Eb", ua: "oa", BF: "UI", TM: "fw" },
      formatTurn: { XJ: "YN", yc: "Cc" },
      permissionRequest: { Ig: "Lf" },
      planRequest: { Fb: "Eb", ua: "oa", VE: "pA", hi: "Kg" },
      planChoice: { aja: "pda" },
      questionRequest: { Ig: "Lf", Qj: "Gk", hi: "Kg" },
      answer: { fk: "dm", VN: "tS", HY: "K3" },
      session: { Vh: "Si", xe: "Ke" },
      turn: { Yu: "zv", Tf: "uf" },
      stream: { Oh: "qg", Bx: "fk" },
      user: { Gh: "Ii", Uy: "MB" },
      character: { Nc: "tc" },
      reply: { Oh: "qg", ci: "Yi", jna: "Iva" },
      permissionCard: { Vz: "cD", Ls: "Ar" },
      permissionSummary: { qsa: "MBa", joa: "Rwa", loa: "Twa" },
      questionCard: { Qm: "Go", Qj: "Gk", Ls: "Ar" },
      question: { fk: "dm", dt: "Dm", cj: "Lj" },
      option: { zq: "Jr", recommended: "Yfa" },
      planBlock: "jy",
      plan: { XDa: "EOa", FOa: "yAa" },
      errors: { IC: "FD" }
    }
  };

  // ts/frontend_dec02_settings.ts
  var DECEMBER_02_AGENT_SETTINGS = {
    queryClient: "tb",
    requestClient: "ha",
    exports: {
      projectService: "EL",
      projectKey: "tL",
      modelService: "RM",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "uJ",
      locale: "Mi",
      modelOptions: "VR",
      defaultModel: "RR",
      selectModel: "Mdc",
      aspectLabels: "zH",
      videoAspects: "P3b",
      imageAspect: "Kdc",
      videoAspect: "Ldc",
      request: "uC",
      settings: "lL",
      mask: "Zr",
      card: "FO",
      rpc: "LA",
      updateMethod: "-",
      finish: "cc",
      message: "Ol",
      maskPaths: "Xr",
      string: "Ks",
      strings: "Dx",
      enumValue: "Jv",
      integer: "yx",
      boolean: "av",
      setCards: "ifc",
      setMemoryEnabled: "hfc"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "Qv",
      updateMethod: {
        values: { Xa: "Kcr7Ub", hb: false },
        exports: { kb: "vC", mb: "uC" },
        marker: "DA"
      }
    },
    wire: {
      metadata: "To",
      encode: "Fb",
      methods: {
        NL: "XP",
        PH: "rL",
        QH: "sL",
        rR: "jW",
        sR: "kW",
        Pg: "Fh",
        bz: "UB",
        QY: "W3",
        ZY: "f4",
        YN: "xS",
        cO: "AS",
        ML: "VP",
        Ww: "Cz",
        xl: "Ol",
        Vl: "Dn",
        mB: "JE",
        KH: "jL",
        MH: "oL"
      },
      groups: "Wf",
      imageModels: "Jz",
      videoModels: "Km",
      tierDefaults: "PA",
      families: "wx",
      usages: "pn",
      modelId: "Ye",
      preferredModel: "Zia"
    }
  };

  // ts/frontend_dec02_upload.ts
  var DECEMBER_02_ATTACHMENTS = {
    store: "Ug",
    tiles: "ka",
    tileQuery: "rc",
    dispatcher: "Ve",
    injector: "rb",
    consent: "nT",
    exports: {
      reference: "TR",
      message: "aUc",
      text: "eM",
      id: "VO",
      validateFiles: "eT",
      isVideo: "bT",
      mimeType: "q6b",
      imageSize: "aT",
      videoInfo: "y6b",
      confirmUpload: "mT"
    },
    fields: {
      character: "tc",
      text: "Mc",
      references: "oc",
      accepted: "AD",
      errors: "ws",
      duration: "Jv",
      workflow: "Gf",
      media: "ni",
      file: "Yo",
      date: "Vb",
      dimensions: "Jc",
      completion: "Wn",
      project: "oa"
    }
  };
  var DECEMBER_02_PAGE = {
    page: "tw",
    lifecycle: "ya",
    destroyed: "Pa",
    project: "oa"
  };

  // ts/frontend_dec01_agent.ts
  var DECEMBER_01_AGENT = {
    page: "aw",
    transport: "na",
    injector: "tb",
    composer: "d3",
    canSend: "Bb",
    permissions: "A1",
    questions: "B1",
    project: "oa",
    lifecycle: "wa",
    destroyed: "Qa",
    exports: {
      allocate: "sP",
      init: "vYb",
      sessionList: "tYb",
      readSession: "uYb",
      resume: "HYb",
      rows: "bR",
      metadata: "dR",
      string: "p",
      turnType: "kR",
      turns: "Yw",
      decode: "LVb",
      hydrate: "JWb",
      reply: "fTc",
      permission: "cXc",
      plan: "OVc",
      newEnvelope: "n1",
      setContent: "iR",
      mutable: "Y",
      finish: "Mr",
      newContent: "Bs",
      setParts: "As",
      newPart: "us",
      setText: "ts",
      errors: "YG",
      legacyDecision: "bXc",
      clearLegacyRequest: "rTb",
      oneOf: "js",
      toolEventType: "gR",
      toolEventGroup: "WQ",
      toolResultType: "XQ",
      resultItems: "VQ",
      structFields: "yz",
      valueString: "UQ"
    },
    wire: {
      methods: {
        stop: "Hw",
        deleteSession: "ZO",
        renameSession: "n7",
        clearSession: "ZO",
        permissions: "Na",
        answer: "qD"
      },
      send: { ua: "oa", Oe: "qf", Gn: "Vo", hi: "Eg", Aq: "Jq" },
      hydrate: { BF: "pI", hka: "Qqa", xe: "Ge" },
      resume: { ua: "oa", BF: "pI", TM: "Dz" },
      formatTurn: { XJ: "yN", yc: "Dc" },
      permissionRequest: { Ig: "Xf" },
      planRequest: { ua: "oa", VE: "Mz", hi: "Eg" },
      planChoice: { aja: "Hpa" },
      questionRequest: { Ig: "Xf", Qj: "Ak", hi: "Eg" },
      answer: { fk: "Ll", VN: "FR", HY: "D2" },
      session: { Vh: "Ii", xe: "Ge" },
      turn: { Yu: "mv", Tf: "lf" },
      stream: { Oh: "kg", Bx: "Sj" },
      user: { Gh: "xi", Uy: "eB" },
      character: { Nc: "tc" },
      reply: { Oh: "kg", ci: "Ti", jna: "dua" },
      permissionCard: { Vz: "qC", Ls: "lr" },
      permissionSummary: { qsa: "aAa", joa: "kva", loa: "mva" },
      questionCard: { Qm: "no", Qj: "Ak", Ls: "lr" },
      question: { fk: "Ll", dt: "Cr", cj: "Dj" },
      option: { zq: "xr", recommended: "Aea" },
      planBlock: "Ix",
      plan: { XDa: "XMa", FOa: "Kya" },
      errors: { IC: "RC" }
    }
  };

  // ts/frontend_dec01_settings.ts
  var DECEMBER_01_AGENT_SETTINGS = {
    queryClient: "Wa",
    requestClient: "ha",
    exports: {
      projectService: "PM",
      projectKey: "EM",
      modelService: "SP",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "ZI",
      locale: "Li",
      modelOptions: "ZR",
      defaultModel: "UR",
      selectModel: "ccc",
      aspectLabels: "cH",
      videoAspects: "S1b",
      imageAspect: "acc",
      videoAspect: "bcc",
      request: "$B",
      settings: "tM",
      mask: "Pr",
      card: "$O",
      rpc: "pA",
      updateMethod: "-",
      finish: "bc",
      message: "Kl",
      maskPaths: "Nr",
      string: "ws",
      strings: "lx",
      enumValue: "sv",
      integer: "gx",
      boolean: "Ku",
      setCards: "zdc",
      setMemoryEnabled: "ydc"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "Cv",
      updateMethod: {
        values: { Xa: "Kcr7Ub", kb: false },
        exports: { lb: "aC", ob: "$B" },
        marker: "hA"
      }
    },
    wire: {
      metadata: "Eo",
      encode: "Db",
      methods: {
        NL: "sP",
        PH: "PK",
        QH: "QK",
        rR: "nV",
        sR: "oV",
        Pg: "zh",
        bz: "kB",
        QY: "Q2",
        ZY: "X2",
        YN: "IR",
        cO: "LR",
        ML: "rP",
        Ww: "ez",
        xl: "Gm",
        Vl: "ln",
        mB: "RD",
        KH: "IK",
        MH: "MK"
      },
      groups: "Rf",
      imageModels: "oB",
      videoModels: "zm",
      tierDefaults: "jA",
      families: "Qw",
      usages: "Rm",
      modelId: "Ze",
      preferredModel: "Gha"
    }
  };

  // ts/frontend_dec01_upload.ts
  var DECEMBER_01_ATTACHMENTS = {
    store: "Pg",
    tiles: "la",
    tileQuery: "vc",
    dispatcher: "Qe",
    injector: "tb",
    consent: "pT",
    exports: {
      reference: "WR",
      message: "jRc",
      text: "sL",
      id: "sP",
      validateFiles: "hT",
      isVideo: "eT",
      mimeType: "v4b",
      imageSize: "dT",
      videoInfo: "D4b",
      confirmUpload: "oT"
    },
    fields: {
      character: "tc",
      text: "Mc",
      references: "oc",
      accepted: "MC",
      errors: "Zr",
      duration: "wv",
      workflow: "Cf",
      media: "bi",
      file: "Lo",
      date: "Xb",
      dimensions: "Jc",
      completion: "Jn",
      project: "oa"
    }
  };
  var DECEMBER_01_PAGE = {
    page: "aw",
    lifecycle: "wa",
    destroyed: "Qa",
    project: "oa"
  };

  // ts/frontend_dec03.ts
  var DECEMBER_03_STORE = {
    storeClass: "GP",
    lifecycle: "wa",
    destroyed: "Pa",
    projectId: "oa",
    tilesService: "la",
    queryClient: "ub",
    dispatcher: "vJ",
    rows: "wb",
    tileQuery: "Mb",
    mutator: "ee",
    errorStream: "na",
    componentSlots: ["Ya", "ka", "TT"],
    lContextView: "Wq",
    scene: { clips: "Qc", history: "Pg" },
    mutations: {
      tileId: "Ic",
      tileChange: "xg",
      sceneWorkflows: "hh",
      sceneCollection: "Fc",
      sceneCreated: "gib",
      sceneId: "wc",
      trimStart: "Ug",
      trimEnd: "Rg"
    }
  };
  var DECEMBER_03_SNAPSHOT = {
    tile: { trashed: "yb", parentCollection: "Fc" },
    trim: { mediaStart: "Nc", mediaEnd: "Sc", clipStart: "vj", clipEnd: "lj", clipDuration: "Dc" },
    media: {
      container: "Rb",
      url: "oc",
      status: "od",
      error: "rg",
      dimensions: "Lc",
      duration: "ug",
      date: "Vb",
      uploaded: "Ir",
      uploadSource: "SH"
    },
    character: {
      entity: "Tc",
      looks: "Mg",
      previewMediaId: "Hd",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "bJ", total: "Ju", query: "query", balanceMethod: "FW" }
  };
  var DECEMBER_03_COLLECTION = {
    tileId: "Ic",
    tileChange: "xg",
    moveTarget: "Mk",
    moveTiles: "wb",
    deleteCollections: "Xv"
  };
  var DECEMBER_03_TRASH = {
    entries: "Ev",
    tile: "Ga",
    trashed: "yb",
    date: "Xb",
    destination: "ln",
    sceneWorkflows: "hh"
  };
  var DECEMBER_03_BIO = { tileId: "Ic", tileChange: "xg", notes: "PA" };
  var DECEMBER_03_CREATE = {
    lifecycle: "wa",
    destroyed: "Pa",
    entityKinds: ["Oz"],
    collections: ["kb"],
    completions: ["Oe"],
    created: ["UP"]
  };
  var DECEMBER_03_PREVIEW = {
    lifecycle: "wa",
    destroyed: "Pa",
    upload: "X_",
    marker: "Bja",
    portrait: "ka",
    body: "ma",
    source: "LIa",
    busy: "CE",
    footerBusy: "Oh",
    pickerAssets: "ka",
    pickerSelect: "lp"
  };
  var DECEMBER_03_VOICE = {
    lifecycle: "wa",
    destroyed: "Pa",
    voiceMap: "s5",
    selectedVoice: "W9",
    selectedRecord: "IDa",
    changeEmitter: "bma",
    emptyMap: false
  };
  var DECEMBER_03_VOICE_CONFIRMATION = {
    editor: "ww",
    entityQuery: "ma",
    savedVoice: "Lyb",
    selectedVoice: "W9",
    previewSaved: "IO",
    pickerSelection: "lp"
  };

  // ts/frontend_dec03_agent.ts
  var DECEMBER_03_AGENT = {
    page: "Aw",
    transport: "na",
    injector: "tb",
    composer: "R2",
    canSend: "Cb",
    permissions: "p1",
    questions: "r1",
    project: "oa",
    lifecycle: "wa",
    destroyed: "Pa",
    exports: {
      allocate: "QK",
      init: "j2b",
      sessionList: "h2b",
      readSession: "i2b",
      resume: "y2b",
      rows: "JQ",
      metadata: "LQ",
      string: "p",
      turnType: "WQ",
      turns: "xx",
      decode: "D_b",
      hydrate: "w0b",
      reply: "xZc",
      permission: "s2c",
      plan: "g1c",
      newEnvelope: "c1",
      setContent: "RQ",
      mutable: "Y",
      finish: "as",
      newContent: "Ss",
      setParts: "Rs",
      newPart: "Ls",
      setText: "Ks",
      errors: "EH",
      legacyDecision: "r2c",
      clearLegacyRequest: "YXb",
      oneOf: "zs",
      toolEventType: "OQ",
      toolEventGroup: "DQ",
      toolResultType: "EQ",
      resultItems: "CQ",
      structFields: "bA",
      valueString: "BQ"
    },
    wire: {
      methods: {
        stop: "Dx",
        deleteSession: "fQ",
        renameSession: "v9",
        clearSession: "fQ",
        permissions: "Na",
        answer: "EE"
      },
      send: { Fb: "Bb", ua: "oa", Oe: "qf", Gn: "yp", hi: "Tf", Aq: "dr" },
      hydrate: { BF: "xJ", hka: "Bta", xe: "ze" },
      resume: { Fb: "Bb", ua: "oa", BF: "xJ", TM: "zw" },
      formatTurn: { XJ: "xO", yc: "Ec" },
      permissionRequest: { Ig: "Df" },
      planRequest: { Fb: "Bb", ua: "oa", VE: "KA", hi: "Tf" },
      planChoice: { aja: "pW" },
      questionRequest: { Ig: "Df", Qj: "Jk", hi: "Tf" },
      answer: { fk: "hm", VN: "RS", HY: "B4" },
      session: { Vh: "Wh", xe: "ze" },
      turn: { Yu: "Ov", Tf: "df" },
      stream: { Oh: "jg", Bx: "zi" },
      user: { Gh: "Mi", Uy: "lC" },
      character: { Nc: "nc" },
      reply: { Oh: "jg", ci: "ej", jna: "Nwa" },
      permissionCard: { Vz: "yD", Ls: "Hr" },
      permissionSummary: { qsa: "WCa", joa: "Vxa", loa: "Xxa" },
      questionCard: { Qm: "Lo", Qj: "Jk", Ls: "Hr" },
      question: { fk: "hm", dt: "Gm", cj: "Tj" },
      option: { zq: "Rr", recommended: "Rga" },
      planBlock: "Ey",
      plan: { XDa: "WPa", FOa: "GBa" },
      errors: { IC: "YD" }
    }
  };

  // ts/frontend_dec03_settings.ts
  var DECEMBER_03_AGENT_SETTINGS = {
    queryClient: "ub",
    requestClient: "ka",
    exports: {
      projectService: "UK",
      projectKey: "LK",
      modelService: "gM",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "bJ",
      locale: "Si",
      modelOptions: "HR",
      defaultModel: "DR",
      selectModel: "cgc",
      aspectLabels: "IH",
      videoAspects: "z6b",
      imageAspect: "$fc",
      videoAspect: "agc",
      request: "HC",
      settings: "HK",
      mask: "ds",
      card: "dO",
      rpc: "XA",
      updateMethod: "-",
      finish: "bc",
      message: "Ul",
      maskPaths: "bs",
      string: "Ns",
      strings: "Lx",
      enumValue: "Pv",
      integer: "Gx",
      boolean: "gv",
      setCards: "Ahc",
      setMemoryEnabled: "zhc"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "iw",
      updateMethod: {
        values: { Za: "Kcr7Ub", lb: false },
        exports: { mb: "IC", ob: "HC" },
        marker: "PA"
      }
    },
    wire: {
      metadata: "Yo",
      encode: "Gb",
      methods: {
        NL: "AQ",
        PH: "ML",
        QH: "NL",
        rR: "KW",
        sR: "LW",
        Pg: "Nh",
        bz: "rC",
        QY: "N4",
        ZY: "U4",
        YN: "VS",
        cO: "YS",
        ML: "yQ",
        Ww: "Yz",
        xl: "Ql",
        Vl: "Hn",
        mB: "kF",
        KH: "FL",
        MH: "JL"
      },
      groups: "If",
      imageModels: "qw",
      videoModels: "Nm",
      tierDefaults: "jx",
      families: "Nx",
      usages: "un",
      modelId: "Qe",
      preferredModel: "Zja"
    }
  };

  // ts/frontend_dec03_upload.ts
  var DECEMBER_03_ATTACHMENTS = {
    store: "Ya",
    tiles: "ka",
    tileQuery: "Mb",
    dispatcher: "Ye",
    injector: "tb",
    consent: "aT",
    exports: {
      reference: "FR",
      message: "sXc",
      text: "uL",
      id: "QK",
      validateFiles: "SS",
      isVideo: "PS",
      mimeType: "c9b",
      imageSize: "OS",
      videoInfo: "j9b",
      confirmUpload: "$S"
    },
    fields: {
      character: "nc",
      text: "Oc",
      references: "qc",
      accepted: "UD",
      errors: "Js",
      duration: "bw",
      workflow: "Of",
      media: "Bi",
      file: "Ho",
      date: "Vb",
      dimensions: "Lc",
      completion: "eo",
      project: "oa"
    }
  };
  var DECEMBER_03_PAGE = {
    page: "Aw",
    lifecycle: "wa",
    destroyed: "Pa",
    project: "oa"
  };

  // ts/frontend_dec04.ts
  var DECEMBER_04_STORE = {
    storeClass: "dP",
    lifecycle: "wa",
    destroyed: "Qa",
    projectId: "oa",
    tilesService: "la",
    queryClient: "ub",
    dispatcher: "vK",
    rows: "wb",
    tileQuery: "Nb",
    mutator: "rh",
    errorStream: "na",
    componentSlots: ["ha", "la", "ka", "na", "Ya", "nV"],
    lContextView: "jr",
    scene: { clips: "Sc", history: "Vg" },
    mutations: {
      tileId: "Hc",
      tileChange: "Dg",
      sceneWorkflows: "qh",
      sceneCollection: "Fc",
      sceneCreated: "slb",
      sceneId: "vc",
      trimStart: "Zg",
      trimEnd: "Xg"
    }
  };
  var DECEMBER_04_SNAPSHOT = {
    tile: { trashed: "Ab", parentCollection: "Fc" },
    trim: { mediaStart: "Nc", mediaEnd: "Qc", clipStart: "Cj", clipEnd: "tj", clipDuration: "Cc" },
    media: {
      container: "Ub",
      url: "tc",
      status: "od",
      error: "wg",
      dimensions: "Lc",
      duration: "zg",
      date: "Wb",
      uploaded: "Vr",
      uploadSource: "pJ"
    },
    character: {
      entity: "Rc",
      looks: "Tg",
      previewMediaId: "Jd",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "eL", total: "gv", query: "query", balanceMethod: "ZX" }
  };
  var DECEMBER_04_COLLECTION = {
    tileId: "Hc",
    tileChange: "Dg",
    moveTarget: "Xk",
    moveTiles: "wb",
    deleteCollections: "ww"
  };
  var DECEMBER_04_TRASH = {
    entries: "Yv",
    tile: "Ga",
    trashed: "Ab",
    date: "Xb",
    destination: "Fn",
    sceneWorkflows: "qh"
  };
  var DECEMBER_04_BIO = { tileId: "Hc", tileChange: "Dg", notes: "zB" };
  var DECEMBER_04_CREATE = {
    lifecycle: "wa",
    destroyed: "Qa",
    entityKinds: ["zA"],
    collections: ["mb"],
    completions: ["Re"],
    created: ["gR"]
  };
  var DECEMBER_04_PREVIEW = {
    lifecycle: "wa",
    destroyed: "Qa",
    upload: "H1",
    marker: "wla",
    portrait: "ka",
    body: "ma",
    source: "mLa",
    busy: "jF",
    footerBusy: "Wh",
    pickerAssets: "ka",
    pickerSelect: "Lma"
  };
  var DECEMBER_04_VOICE = {
    lifecycle: "wa",
    destroyed: "Qa",
    voiceMap: "f7",
    selectedVoice: "Maa",
    selectedRecord: "eGa",
    changeEmitter: "Bca",
    emptyMap: false
  };
  var DECEMBER_04_VOICE_CONFIRMATION = {
    editor: "Gw",
    entityQuery: "ma",
    savedVoice: "nCb",
    selectedVoice: "Maa",
    previewSaved: "SP",
    pickerSelection: "Ip"
  };

  // ts/frontend_dec04_agent.ts
  var DECEMBER_04_AGENT = {
    page: "Kw",
    transport: "na",
    injector: "lb",
    composer: "K2",
    canSend: "Db",
    permissions: "k1",
    questions: "m1",
    project: "oa",
    lifecycle: "wa",
    destroyed: "Qa",
    exports: {
      allocate: "gK",
      init: "C3b",
      sessionList: "A3b",
      readSession: "B3b",
      resume: "S3b",
      rows: "kQ",
      metadata: "mQ",
      string: "p",
      turnType: "xQ",
      turns: "Hx",
      decode: "W0b",
      hydrate: "P1b",
      reply: "t2c",
      permission: "r6c",
      plan: "n6c",
      newEnvelope: "X0",
      setContent: "sQ",
      mutable: "Y",
      finish: "gs",
      newContent: "Ys",
      setParts: "Xs",
      newPart: "Rs",
      setText: "Qs",
      errors: "UG",
      legacyDecision: "q6c",
      clearLegacyRequest: "oZb",
      oneOf: "Fs",
      toolEventType: "pQ",
      toolEventGroup: "eQ",
      toolResultType: "fQ",
      resultItems: "dQ",
      structFields: "mA",
      valueString: "cQ"
    },
    wire: {
      methods: {
        stop: "hy",
        deleteSession: "qR",
        renameSession: "jaa",
        clearSession: "qR",
        permissions: "Na",
        answer: "lF"
      },
      send: { Fb: "Bb", ua: "oa", Oe: "vf", Gn: "Np", hi: "Vf", Aq: "rr" },
      hydrate: { BF: "xK", hka: "Jva", xe: "Ae" },
      resume: { Fb: "Bb", ua: "oa", BF: "xK", TM: "Xw" },
      formatTurn: { XJ: "zs", yc: "Ac" },
      permissionRequest: { Ig: "If" },
      planRequest: { Fb: "Bb", ua: "oa", VE: "uB", hi: "Vf" },
      planChoice: { aja: "KX" },
      questionRequest: { Ig: "If", Qj: "Uk", hi: "Vf" },
      answer: { fk: "vm", VN: "lU", HY: "q6" },
      session: { Vh: "Ph", xe: "Ae" },
      turn: { Yu: "lw", Tf: "Qe" },
      stream: { Oh: "kg", Bx: "Gi" },
      user: { Gh: "Ti", Uy: "VC" },
      character: { Nc: "Zb" },
      reply: { Oh: "kg", ci: "lj", jna: "cza" },
      permissionCard: { Vz: "fE", Ls: "Ur" },
      permissionSummary: { qsa: "rFa", joa: "mAa", loa: "oAa" },
      questionCard: { Qm: "Wo", Qj: "Uk", Ls: "Ur" },
      question: { fk: "vm", dt: "Vm", cj: "dk" },
      option: { zq: "Ml", recommended: "Sia" },
      planBlock: "qx",
      plan: { XDa: "DSa", FOa: "YDa" },
      errors: { IC: "FE" }
    }
  };

  // ts/frontend_dec04_settings.ts
  var DECEMBER_04_AGENT_SETTINGS = {
    queryClient: "ub",
    requestClient: "ka",
    exports: {
      projectService: "jK",
      projectKey: "bK",
      modelService: "yL",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "rI",
      locale: "Ui",
      modelOptions: "jR",
      defaultModel: "fR",
      selectModel: "Mhc",
      aspectLabels: "YG",
      videoAspects: "V7b",
      imageAspect: "Ihc",
      videoAspect: "Jhc",
      request: "UC",
      settings: "YJ",
      mask: "js",
      card: "BN",
      rpc: "hB",
      updateMethod: "-",
      finish: "ac",
      message: "Zl",
      maskPaths: "hs",
      string: "Ts",
      strings: "Wx",
      enumValue: "Zv",
      integer: "Rx",
      boolean: "ov",
      setCards: "rjc",
      setMemoryEnabled: "qjc"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "Fw",
      updateMethod: {
        values: { Za: "Kcr7Ub", nb: false },
        exports: { ob: "VC", tb: "UC" },
        marker: "$A"
      }
    },
    wire: {
      metadata: "yp",
      encode: "Gb",
      methods: {
        NL: "LR",
        PH: "UM",
        QH: "VM",
        rR: "fY",
        sR: "gY",
        Pg: "Uh",
        bz: "cD",
        QY: "C6",
        ZY: "J6",
        YN: "oU",
        cO: "rU",
        ML: "JR",
        Ww: "IA",
        xl: "dm",
        Vl: "Zn",
        mB: "QF",
        KH: "NM",
        MH: "RM"
      },
      groups: "Df",
      imageModels: "Sr",
      videoModels: "jn",
      tierDefaults: "Jx",
      families: "sy",
      usages: "Ln",
      modelId: "Te",
      preferredModel: "Wla"
    }
  };

  // ts/frontend_dec04_upload.ts
  var DECEMBER_04_ATTACHMENTS = {
    store: "Ya",
    tiles: "ka",
    tileQuery: "Nb",
    dispatcher: "Ve",
    injector: "lb",
    consent: "BS",
    exports: {
      reference: "hR",
      message: "f0c",
      text: "KK",
      id: "gK",
      validateFiles: "sS",
      isVideo: "pS",
      mimeType: "J$b",
      imageSize: "oS",
      videoInfo: "Q$b",
      confirmUpload: "AS"
    },
    fields: {
      character: "Zb",
      text: "Oc",
      references: "uc",
      accepted: "BE",
      errors: "Xs",
      duration: "zw",
      workflow: "Qf",
      media: "Ii",
      file: "To",
      date: "Wb",
      dimensions: "Lc",
      completion: "Ao",
      project: "oa"
    }
  };
  var DECEMBER_04_PAGE = {
    page: "Kw",
    lifecycle: "wa",
    destroyed: "Qa",
    project: "oa"
  };

  // ts/frontend_dec04b.ts
  var DECEMBER_04B_STORE = {
    storeClass: "QO",
    lifecycle: "wa",
    destroyed: "Qa",
    projectId: "oa",
    tilesService: "la",
    queryClient: "ub",
    dispatcher: "PK",
    rows: "wb",
    tileQuery: "Nb",
    mutator: "Eh",
    errorStream: "na",
    componentSlots: ["ha", "la", "ka", "na", "Xa", "LV"],
    lContextView: "qr",
    scene: { clips: "Sc", history: "Wg" },
    mutations: {
      tileId: "Fc",
      tileChange: "Bg",
      sceneWorkflows: "qh",
      sceneCollection: "Gc",
      sceneCreated: "Xmb",
      sceneId: "uc",
      trimStart: "dh",
      trimEnd: "Yg"
    }
  };
  var DECEMBER_04B_SNAPSHOT = {
    tile: { trashed: "Ab", parentCollection: "Gc" },
    trim: { mediaStart: "Oc", mediaEnd: "Qc", clipStart: "Dj", clipEnd: "vj", clipDuration: "Cc" },
    media: {
      container: "Ub",
      url: "xc",
      status: "qd",
      error: "wg",
      dimensions: "Lc",
      duration: "yg",
      date: "Wb",
      uploaded: "bs",
      uploadSource: "LJ"
    },
    character: {
      entity: "Rc",
      looks: "Ug",
      previewMediaId: "Ld",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "zL", total: "qv", query: "query", balanceMethod: "wY" }
  };
  var DECEMBER_04B_COLLECTION = {
    tileId: "Fc",
    tileChange: "Bg",
    moveTarget: "Zk",
    moveTiles: "wb",
    deleteCollections: "Xt"
  };
  var DECEMBER_04B_TRASH = {
    entries: "kw",
    tile: "Ga",
    trashed: "Ab",
    date: "Yb",
    destination: "Hn",
    sceneWorkflows: "qh"
  };
  var DECEMBER_04B_BIO = { tileId: "Fc", tileChange: "Bg", notes: "KB" };
  var DECEMBER_04B_CREATE = {
    lifecycle: "wa",
    destroyed: "Qa",
    entityKinds: ["MA"],
    collections: ["mb"],
    completions: ["We"],
    created: ["CR"]
  };
  var DECEMBER_04B_PREVIEW = {
    lifecycle: "wa",
    destroyed: "Qa",
    upload: "i2",
    marker: "jma",
    portrait: "ka",
    body: "ma",
    source: "tMa",
    busy: "tF",
    footerBusy: "ii",
    pickerAssets: "ka",
    pickerSelect: "Ana"
  };
  var DECEMBER_04B_VOICE = {
    lifecycle: "wa",
    destroyed: "Qa",
    voiceMap: "J7",
    selectedVoice: "tba",
    selectedRecord: "nHa",
    changeEmitter: "kda",
    emptyMap: false
  };
  var DECEMBER_04B_VOICE_CONFIRMATION = {
    editor: "Gw",
    entityQuery: "ma",
    savedVoice: "UDb",
    selectedVoice: "tba",
    previewSaved: "rQ",
    pickerSelection: "Kp"
  };

  // ts/frontend_dec04b_agent.ts
  var DECEMBER_04B_AGENT = {
    page: "Kw",
    transport: "ta",
    injector: "lb",
    composer: "E2",
    canSend: "Db",
    permissions: "d1",
    questions: "f1",
    project: "oa",
    lifecycle: "wa",
    destroyed: "Qa",
    exports: {
      allocate: "XJ",
      init: "g4b",
      sessionList: "e4b",
      readSession: "f4b",
      resume: "w4b",
      rows: "XP",
      metadata: "ZP",
      string: "p",
      turnType: "jQ",
      turns: "Gx",
      decode: "A1b",
      hydrate: "t2b",
      reply: "w4c",
      permission: "A8c",
      plan: "w8c",
      newEnvelope: "Q0",
      setContent: "eQ",
      mutable: "Y",
      finish: "gs",
      newContent: "Ys",
      setParts: "Xs",
      newPart: "Rs",
      setText: "Qs",
      errors: "LG",
      legacyDecision: "z8c",
      clearLegacyRequest: "TZb",
      oneOf: "Fs",
      toolEventType: "bQ",
      toolEventGroup: "RP",
      toolResultType: "SP",
      resultItems: "QP",
      structFields: "mA",
      valueString: "PP"
    },
    wire: {
      methods: {
        stop: "yy",
        deleteSession: "MR",
        renameSession: "Raa",
        clearSession: "MR",
        permissions: "Ma",
        answer: "wF"
      },
      send: { Fb: "Bb", ua: "oa", Oe: "wf", Gn: "Qp", hi: "Xf", Aq: "Hp" },
      hydrate: { BF: "RK", hka: "Ewa", xe: "Ae" },
      resume: { Fb: "Bb", ua: "oa", BF: "RK", TM: "sx" },
      formatTurn: { XJ: "Cq", yc: "Ac" },
      permissionRequest: { Ig: "Jf" },
      planRequest: { Fb: "Bb", ua: "oa", VE: "GB", hi: "Xf" },
      planChoice: { aja: "hY" },
      questionRequest: { Ig: "Jf", Qj: "Wk", hi: "Xf" },
      answer: { fk: "ym", VN: "IU", HY: "S6" },
      session: { Vh: "Ph", xe: "Ae" },
      turn: { Yu: "yw", Tf: "Te" },
      stream: { Oh: "ng", Bx: "Hi" },
      user: { Gh: "Pi", Uy: "LA" },
      character: { Nc: "hc" },
      reply: { Oh: "ng", ci: "lj", jna: "bAa" },
      permissionCard: { Vz: "UB", Ls: "Zr" },
      permissionSummary: { qsa: "wGa", joa: "nBa", loa: "pBa" },
      questionCard: { Qm: "Xo", Qj: "Wk", Ls: "Zr" },
      question: { fk: "ym", dt: "Vm", cj: "fk" },
      option: { zq: "Ql", recommended: "Hja" },
      planBlock: "Ex",
      plan: { XDa: "PTa", FOa: "bFa" },
      errors: { IC: "QE" }
    }
  };

  // ts/frontend_dec04b_settings.ts
  var DECEMBER_04B_AGENT_SETTINGS = {
    queryClient: "ub",
    requestClient: "ka",
    exports: {
      projectService: "$J",
      projectKey: "SJ",
      modelService: "lL",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "iI",
      locale: "Ui",
      modelOptions: "WQ",
      defaultModel: "SQ",
      selectModel: "wic",
      aspectLabels: "PG",
      videoAspects: "A8b",
      imageAspect: "sic",
      videoAspect: "tic",
      request: "OC",
      settings: "OJ",
      mask: "js",
      card: "sN",
      rpc: "iB",
      updateMethod: "-",
      finish: "ac",
      message: "$l",
      maskPaths: "hs",
      string: "Ts",
      strings: "Wx",
      enumValue: "Yv",
      integer: "Rx",
      boolean: "nv",
      setCards: "ckc",
      setMemoryEnabled: "bkc"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "Rw",
      updateMethod: {
        values: { Za: "Kcr7Ub", nb: false },
        exports: { ob: "PC", tb: "OC" },
        marker: "aB"
      }
    },
    wire: {
      metadata: "Ap",
      encode: "Hb",
      methods: {
        NL: "hS",
        PH: "qN",
        QH: "rN",
        rR: "BY",
        sR: "CY",
        Pg: "Vh",
        bz: "pD",
        QY: "g7",
        ZY: "n7",
        YN: "KU",
        cO: "NU",
        ML: "fS",
        Ww: "VA",
        xl: "jm",
        Vl: "ho",
        mB: "dG",
        KH: "jN",
        MH: "nN"
      },
      groups: "Ef",
      imageModels: "Yr",
      videoModels: "jn",
      tierDefaults: "Xx",
      families: "Hy",
      usages: "Nn",
      modelId: "Ze",
      preferredModel: "Jma"
    }
  };

  // ts/frontend_dec04b_upload.ts
  var DECEMBER_04B_ATTACHMENTS = {
    store: "Xa",
    tiles: "ka",
    tileQuery: "Nb",
    dispatcher: "df",
    injector: "lb",
    consent: "qS",
    exports: {
      reference: "UQ",
      message: "i2c",
      text: "AK",
      id: "XJ",
      validateFiles: "gS",
      isVideo: "dS",
      mimeType: "pac",
      imageSize: "cS",
      videoInfo: "wac",
      confirmUpload: "pS"
    },
    fields: {
      character: "hc",
      text: "Pc",
      references: "tc",
      accepted: "ME",
      errors: "dt",
      duration: "Lw",
      workflow: "Qf",
      media: "Ji",
      file: "Uo",
      date: "Wb",
      dimensions: "Lc",
      completion: "Co",
      project: "oa"
    }
  };
  var DECEMBER_04B_PAGE = {
    page: "Kw",
    lifecycle: "wa",
    destroyed: "Qa",
    project: "oa"
  };

  // ts/frontend_dec07.ts
  var DECEMBER_07_STORE = {
    storeClass: "YO",
    lifecycle: "wa",
    destroyed: "Qa",
    projectId: "oa",
    tilesService: "la",
    queryClient: "ob",
    dispatcher: "vL",
    rows: "nb",
    tileQuery: "Vb",
    mutator: "Fh",
    errorStream: "na",
    componentSlots: ["ha", "la", "ka", "na", "Xa", "wW"],
    lContextView: "Gr",
    scene: { clips: "Oc", history: "Wg" },
    mutations: {
      tileId: "Ec",
      tileChange: "Dg",
      sceneWorkflows: "Nf",
      sceneCollection: "Ac",
      sceneCreated: "Sob",
      sceneId: "uc",
      trimStart: "eh",
      trimEnd: "Yg"
    }
  };
  var DECEMBER_07_SNAPSHOT = {
    tile: { trashed: "Ab", parentCollection: "Ac" },
    trim: { mediaStart: "Nc", mediaEnd: "Qc", clipStart: "Lj", clipEnd: "Bj", clipDuration: "yc" },
    media: {
      container: "Tb",
      url: "vc",
      status: "kd",
      error: "Pf",
      dimensions: "Kc",
      duration: "Bg",
      date: "Xb",
      uploaded: "Br",
      uploadSource: "mK"
    },
    character: {
      entity: "Sc",
      looks: "Ug",
      previewMediaId: "Ld",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "fM", total: "Hv", query: "query", balanceMethod: "jZ" }
  };
  var DECEMBER_07_COLLECTION = {
    tileId: "Ec",
    tileChange: "Dg",
    moveTarget: "bl",
    moveTiles: "nb",
    deleteCollections: "bt"
  };
  var DECEMBER_07_TRASH = {
    entries: "Hw",
    tile: "Ea",
    trashed: "Ab",
    date: "Yb",
    destination: "Nn",
    sceneWorkflows: "Nf"
  };
  var DECEMBER_07_BIO = { tileId: "Ec", tileChange: "Dg", notes: "gC" };
  var DECEMBER_07_CREATE = {
    lifecycle: "wa",
    destroyed: "Qa",
    entityKinds: ["jB"],
    collections: ["Ya"],
    completions: ["Ve"],
    created: ["CR"]
  };
  var DECEMBER_07_PREVIEW = {
    lifecycle: "wa",
    destroyed: "Qa",
    upload: "g3",
    marker: "hna",
    portrait: "ka",
    body: "ma",
    source: "zNa",
    busy: "NF",
    footerBusy: "ni",
    pickerAssets: "ka",
    pickerSelect: "zna"
  };
  var DECEMBER_07_VOICE = {
    lifecycle: "wa",
    destroyed: "Qa",
    voiceMap: "D8",
    selectedVoice: "lca",
    selectedRecord: "tIa",
    changeEmitter: "hea",
    emptyMap: false
  };
  var DECEMBER_07_VOICE_CONFIRMATION = {
    editor: "kx",
    entityQuery: "ma",
    savedVoice: "UFb",
    selectedVoice: "lca",
    previewSaved: "IT",
    pickerSelection: "Zp"
  };

  // ts/frontend_dec07_agent.ts
  var DECEMBER_07_AGENT = {
    page: "ox",
    transport: "ta",
    injector: "kb",
    composer: "C2",
    canSend: "Db",
    permissions: "a1",
    questions: "c1",
    project: "oa",
    lifecycle: "wa",
    destroyed: "Qa",
    exports: {
      allocate: "UJ",
      init: "fnc",
      sessionList: "dnc",
      readSession: "enc",
      resume: "vnc",
      rows: "mT",
      metadata: "oT",
      string: "p",
      turnType: "BT",
      turns: "Ir",
      decode: "zkc",
      hydrate: "hlc",
      reply: "nad",
      permission: "yed",
      plan: "wed",
      newEnvelope: "N0",
      setContent: "uT",
      mutable: "As",
      finish: "Cs",
      newContent: "qt",
      setParts: "pt",
      newPart: "jt",
      setText: "it",
      errors: "bG",
      legacyDecision: "xed",
      clearLegacyRequest: "Fkc",
      oneOf: "Ys",
      toolEventType: "rT",
      toolEventGroup: "gT",
      toolResultType: "hT",
      resultItems: "fT",
      structFields: "BA",
      valueString: "eT"
    },
    wire: {
      methods: {
        stop: "Sy",
        deleteSession: "rN",
        renameSession: "Iba",
        clearSession: "rN",
        permissions: "Na",
        answer: "PF"
      },
      send: { Fb: "Bb", ua: "oa", Oe: "uf", Gn: "gq", hi: "Yf", Aq: "Vp" },
      hydrate: { BF: "xL", hka: "Lxa", xe: "Ae" },
      resume: { Fb: "Bb", ua: "oa", BF: "xL", TM: "Lx" },
      formatTurn: { XJ: "Sq", yc: "xc" },
      permissionRequest: { Ig: "Lf" },
      planRequest: { Fb: "Bb", ua: "oa", VE: "GB", hi: "Yf" },
      planChoice: { aja: "VY" },
      questionRequest: { Ig: "Lf", Qj: "Jk", hi: "Yf" },
      answer: { fk: "Fm", VN: "sV", HY: "L7" },
      session: { Vh: "Uh", xe: "Ae" },
      turn: { Yu: "Uw", Tf: "Te" },
      stream: { Oh: "rg", Bx: "Mi" },
      user: { Gh: "Ui", Uy: "iB" },
      character: { Nc: "hc" },
      reply: { Oh: "rg", ci: "qj", jna: "jBa" },
      permissionCard: { Vz: "oC", Ls: "Ar" },
      permissionSummary: { qsa: "CHa", joa: "tCa", loa: "vCa" },
      questionCard: { Qm: "Ho", Qj: "Jk", Ls: "Ar" },
      question: { fk: "Fm", dt: "Rn", cj: "kk" },
      option: { zq: "Vl", recommended: "Fka" },
      planBlock: "Yx",
      plan: { XDa: "ZUa", FOa: "gGa" },
      errors: { IC: "nF" }
    }
  };

  // ts/frontend_dec07_settings.ts
  var DECEMBER_07_AGENT_SETTINGS = {
    queryClient: "ob",
    requestClient: "ka",
    exports: {
      projectService: "PL",
      projectKey: "NL",
      modelService: "eL",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "AH",
      locale: "gj",
      modelOptions: "rP",
      defaultModel: "pP",
      selectModel: "F4b",
      aspectLabels: "fG",
      videoAspects: "B4b",
      imageAspect: "t6b",
      videoAspect: "u6b",
      request: "uC",
      settings: "bC",
      mask: "Fs",
      card: "wN",
      rpc: "jB",
      updateMethod: "-",
      finish: "ec",
      message: "om",
      maskPaths: "Ds",
      string: "lt",
      strings: "By",
      enumValue: "Bw",
      integer: "wy",
      boolean: "Ov",
      setCards: "xgc",
      setMemoryEnabled: "wgc"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "vx",
      updateMethod: {
        values: { mb: "Kcr7Ub", rb: false },
        exports: { tb: "vC", wb: "uC" },
        marker: "dB"
      }
    },
    wire: {
      metadata: "Op",
      encode: "Hb",
      methods: {
        NL: "RN",
        PH: "ZN",
        QH: "bO",
        rR: "oZ",
        sR: "pZ",
        Pg: "Vh",
        bz: "JD",
        QY: "X7",
        ZY: "g8",
        YN: "uV",
        cO: "yV",
        ML: "VS",
        Ww: "yu",
        xl: "Kl",
        Vl: "En",
        mB: "zG",
        KH: "SN",
        MH: "WN"
      },
      groups: "Ff",
      imageModels: "ws",
      videoModels: "rn",
      tierDefaults: "Fw",
      families: "dz",
      usages: "Un",
      modelId: "Ye",
      preferredModel: "Hna"
    }
  };

  // ts/frontend_dec07_upload.ts
  var DECEMBER_07_ATTACHMENTS = {
    store: "Xa",
    tiles: "ka",
    tileQuery: "Vb",
    dispatcher: "Ze",
    injector: "kb",
    consent: "AR",
    exports: {
      reference: "iQ",
      message: "Y8c",
      text: "vK",
      id: "UJ",
      validateFiles: "yR",
      isVideo: "rR",
      mimeType: "S$b",
      imageSize: "wR",
      videoInfo: "Y$b",
      confirmUpload: "BR"
    },
    fields: {
      character: "hc",
      text: "Pc",
      references: "qc",
      accepted: "iF",
      errors: "vt",
      duration: "nx",
      workflow: "Uf",
      media: "Oi",
      file: "qp",
      date: "Xb",
      dimensions: "Kc",
      completion: "Qo",
      project: "oa"
    }
  };
  var DECEMBER_07_PAGE = {
    page: "ox",
    lifecycle: "wa",
    destroyed: "Qa",
    project: "oa"
  };

  // ts/frontend_dec07b.ts
  var DECEMBER_07B_STORE = {
    storeClass: "RO",
    lifecycle: "wa",
    destroyed: "Qa",
    projectId: "oa",
    tilesService: "la",
    queryClient: "nb",
    dispatcher: "UL",
    rows: "ob",
    tileQuery: "Tb",
    mutator: "Ih",
    errorStream: "na",
    componentSlots: ["ha", "la", "ka", "na", "hb", "iX"],
    lContextView: "Pr",
    scene: { clips: "Oc", history: "Tg" },
    mutations: {
      tileId: "Ec",
      tileChange: "Gg",
      sceneWorkflows: "Jf",
      sceneCollection: "xc",
      sceneCreated: "tpb",
      sceneId: "uc",
      trimStart: "jh",
      trimEnd: "eh"
    }
  };
  var DECEMBER_07B_SNAPSHOT = {
    tile: { trashed: "Ab", parentCollection: "xc" },
    trim: { mediaStart: "Pc", mediaEnd: "Qc", clipStart: "Rj", clipEnd: "Ij", clipDuration: "zc" },
    media: {
      container: "Vb",
      url: "vc",
      status: "Zc",
      error: "Uf",
      dimensions: "Kc",
      duration: "Dg",
      date: "Yb",
      uploaded: "Jr",
      uploadSource: "LK"
    },
    character: {
      entity: "Tc",
      looks: "Yg",
      previewMediaId: "Nd",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: { service: "LF", total: "Xv", query: "query", balanceMethod: "SZ" }
  };
  var DECEMBER_07B_COLLECTION = {
    tileId: "Ec",
    tileChange: "Gg",
    moveTarget: "Hj",
    moveTiles: "ob",
    deleteCollections: "wt"
  };
  var DECEMBER_07B_TRASH = {
    entries: "Ww",
    tile: "Ea",
    trashed: "Ab",
    date: "hc",
    destination: "Sn",
    sceneWorkflows: "Jf"
  };
  var DECEMBER_07B_BIO = { tileId: "Ec", tileChange: "Gg", notes: "wC" };
  var DECEMBER_07B_CREATE = {
    lifecycle: "wa",
    destroyed: "Qa",
    entityKinds: ["yB"],
    collections: ["Ya"],
    completions: ["Ye"],
    created: ["hS"]
  };
  var DECEMBER_07B_PREVIEW = {
    lifecycle: "wa",
    destroyed: "Qa",
    upload: "f4",
    marker: "boa",
    portrait: "ka",
    body: "ma",
    source: "HOa",
    busy: "nG",
    footerBusy: "Bi",
    pickerAssets: "ka",
    pickerSelect: "Ana"
  };
  var DECEMBER_07B_VOICE = {
    lifecycle: "wa",
    destroyed: "Qa",
    voiceMap: "E9",
    selectedVoice: "ida",
    selectedRecord: "DJa",
    changeEmitter: "Zea",
    emptyMap: false
  };
  var DECEMBER_07B_VOICE_CONFIRMATION = {
    editor: "px",
    entityQuery: "ma",
    savedVoice: "BHb",
    selectedVoice: "ida",
    previewSaved: "lU",
    pickerSelection: "mq"
  };

  // solas: build 20261208.18 — campos do store derivados ao vivo (KO); demais formatos herdados do 07B.
  var DECEMBER_08_STORE = {
    ...DECEMBER_07B_STORE,
    storeClass: "KO",
    tilesService: "la",
    queryClient: "lb",
    dispatcher: "dM",
    rows: "nb",
    tileQuery: "Fb",
    mutator: "ha",
    componentSlots: ["Xa", "ka", "iS", "ha", "la", "na", "hb", "iX"],
    mutations: { ...DECEMBER_07B_STORE.mutations, tileId: "Fc", tileChange: "Ng" }
  };
  // ts/frontend_dec07b_agent.ts
  var DECEMBER_07B_AGENT = {
    page: "tx",
    transport: "va",
    injector: "lb",
    composer: "y2",
    canSend: "Db",
    permissions: "V0",
    questions: "X0",
    project: "oa",
    lifecycle: "wa",
    destroyed: "Qa",
    exports: {
      allocate: "LJ",
      init: "Joc",
      sessionList: "Hoc",
      readSession: "Ioc",
      resume: "$oc",
      rows: "fT",
      metadata: "hT",
      string: "p",
      turnType: "tT",
      turns: "Lr",
      decode: "cmc",
      hydrate: "Kmc",
      reply: "fcd",
      permission: "qgd",
      plan: "ogd",
      newEnvelope: "H0",
      setContent: "nT",
      mutable: "Ds",
      finish: "Fs",
      newContent: "tt",
      setParts: "st",
      newPart: "mt",
      setText: "lt",
      errors: "LF",
      legacyDecision: "pgd",
      clearLegacyRequest: "imc",
      oneOf: "at",
      toolEventType: "kT",
      toolEventGroup: "$S",
      toolResultType: "aT",
      resultItems: "ZS",
      structFields: "vA",
      valueString: "YS"
    },
    wire: {
      methods: {
        stop: "gz",
        busy: "ma",
        deleteSession: "PN",
        renameSession: "Eca",
        clearSession: "PN",
        permissions: "Ma",
        answer: "pG"
      },
      send: { Fb: "Bb", ua: "oa", Oe: "rf", Gn: "rq", hi: "ff", Aq: "hq" },
      hydrate: { BF: "WL", hka: "Wya", xe: "re" },
      resume: { Fb: "Bb", ua: "oa", BF: "WL", TM: "Xx" },
      formatTurn: { XJ: "er", yc: "wc" },
      permissionRequest: { Ig: "Nf" },
      planRequest: { Fb: "Bb", ua: "oa", VE: "XB", hi: "ff" },
      planChoice: { aja: "FZ" },
      questionRequest: { Ig: "Nf", Qj: "Qk", hi: "ff" },
      answer: { fk: "Im", VN: "dW", HY: "M8" },
      session: { Vh: "kh", xe: "re" },
      turn: { Yu: "mx", Tf: "Qe" },
      stream: { Oh: "ug", Bx: "Ki" },
      user: { Gh: "dj", Uy: "xB" },
      character: { Nc: "jc" },
      reply: { Oh: "ug", ci: "Aj", jna: "vCa" },
      permissionCard: { Vz: "FC", Ls: "Ir" },
      permissionSummary: { qsa: "MIa", joa: "GDa", loa: "IDa" },
      questionCard: { Qm: "Mo", Qj: "Qk", Ls: "Ir" },
      question: { fk: "Im", dt: "Wn", cj: "xk" },
      option: { zq: "dm", recommended: "vla" },
      planBlock: "oy",
      plan: { XDa: "kWa", FOa: "pHa" },
      errors: { IC: "NF" }
    }
  };

  // ts/frontend_dec07b_settings.ts
  var DECEMBER_07B_AGENT_SETTINGS = {
    queryClient: "nb",
    requestClient: "ka",
    exports: {
      projectService: "HL",
      projectKey: "FL",
      modelService: "WK",
      modelKey: "-",
      fetchModels: "-",
      serviceTier: "kH",
      locale: "gj",
      modelOptions: "jP",
      defaultModel: "hP",
      selectModel: "P5b",
      aspectLabels: "QF",
      videoAspects: "L5b",
      imageAspect: "F7b",
      videoAspect: "G7b",
      request: "dC",
      settings: "LB",
      mask: "Is",
      card: "oN",
      rpc: "cB",
      updateMethod: "-",
      finish: "ec",
      message: "om",
      maskPaths: "Gs",
      string: "ot",
      strings: "Gy",
      enumValue: "Gw",
      integer: "By",
      boolean: "Sv",
      setCards: "Mhc",
      setMemoryEnabled: "Lhc"
    },
    local: {
      modelKey: ["MODEL_CONFIG"],
      fetchModels: "Gx",
      updateMethod: {
        values: { mb: "Kcr7Ub", rb: false },
        exports: { tb: "eC", wb: "dC" },
        marker: "XA"
      }
    },
    wire: {
      metadata: "Wp",
      encode: "Hb",
      methods: {
        NL: "pO",
        PH: "yO",
        QH: "zO",
        rR: "XZ",
        sR: "YZ",
        Pg: "Vh",
        bz: "hE",
        QY: "Z8",
        ZY: "i9",
        YN: "gW",
        cO: "kW",
        ML: "zT",
        Ww: "Ou",
        xl: "Rl",
        Vl: "In",
        mB: "YG",
        KH: "rO",
        MH: "vO"
      },
      groups: "Gf",
      imageModels: "Js",
      videoModels: "wn",
      tierDefaults: "Uw",
      families: "rz",
      usages: "Zn",
      modelId: "df",
      preferredModel: "Doa"
    }
  };

  // ts/frontend_dec07b_upload.ts
  var DECEMBER_07B_ATTACHMENTS = {
    store: "hb",
    tiles: "ka",
    tileQuery: "Tb",
    dispatcher: "hf",
    injector: "lb",
    consent: "qR",
    exports: {
      reference: "ZP",
      message: "P$c",
      text: "lK",
      id: "LJ",
      validateFiles: "oR",
      isVideo: "hR",
      mimeType: "gbc",
      imageSize: "mR",
      videoInfo: "mbc",
      confirmUpload: "rR"
    },
    fields: {
      character: "jc",
      text: "Lc",
      references: "qc",
      accepted: "HF",
      errors: "It",
      duration: "Ax",
      workflow: "Zf",
      media: "Pi",
      file: "Ep",
      date: "Yb",
      dimensions: "Kc",
      completion: "Vo",
      project: "oa"
    }
  };
  var DECEMBER_07B_PAGE = {
    page: "tx",
    lifecycle: "wa",
    destroyed: "Qa",
    project: "oa"
  };

  // ts/frontend_recent.ts
  var RECENT_BUILDS = [
    ["boq_labs-ai-sandbox-frontend_20261129.06_p0", {
      projectStore: NOVEMBER_29_STORE,
      snapshot: NOVEMBER_29_SNAPSHOT,
      voiceConfirmation: NOVEMBER_29_VOICE_CONFIRMATION,
      characterPreview: NOVEMBER_29_PREVIEW,
      characterVoice: NOVEMBER_29_VOICE,
      characterCreate: NOVEMBER_29_CREATE,
      projectTitle: { saveEmitter: "cYa", stateSignal: "state" },
      operations: {
        collection_write: NOVEMBER_29_COLLECTION,
        asset_trash_store: NOVEMBER_29_TRASH,
        character_bio: NOVEMBER_29_BIO,
        agent_chat: NOVEMBER_29_AGENT,
        agent_attachments: NOVEMBER_29_ATTACHMENTS,
        project_upload: { page: NOVEMBER_29_PAGE, media: NOVEMBER_29_ATTACHMENTS },
        agent_settings: NOVEMBER_29_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261201.00_p0", {
      projectStore: DECEMBER_01_STORE,
      snapshot: DECEMBER_01_SNAPSHOT,
      voiceConfirmation: DECEMBER_01_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_01_PREVIEW,
      characterVoice: DECEMBER_01_VOICE,
      characterCreate: DECEMBER_01_CREATE,
      projectTitle: { saveEmitter: "y_a", stateSignal: "state" },
      operations: {
        collection_write: DECEMBER_01_COLLECTION,
        asset_trash_store: DECEMBER_01_TRASH,
        character_bio: DECEMBER_01_BIO,
        agent_chat: DECEMBER_01_AGENT,
        agent_attachments: DECEMBER_01_ATTACHMENTS,
        project_upload: { page: DECEMBER_01_PAGE, media: DECEMBER_01_ATTACHMENTS },
        agent_settings: DECEMBER_01_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261202.00_p0", {
      projectStore: DECEMBER_02_STORE,
      snapshot: DECEMBER_02_SNAPSHOT,
      voiceConfirmation: DECEMBER_02_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_02_PREVIEW,
      characterVoice: DECEMBER_02_VOICE,
      characterCreate: DECEMBER_02_CREATE,
      projectTitle: { saveEmitter: "k1a", stateSignal: "state" },
      operations: {
        collection_write: DECEMBER_02_COLLECTION,
        asset_trash_store: DECEMBER_02_TRASH,
        character_bio: DECEMBER_02_BIO,
        agent_chat: DECEMBER_02_AGENT,
        agent_attachments: DECEMBER_02_ATTACHMENTS,
        project_upload: { page: DECEMBER_02_PAGE, media: DECEMBER_02_ATTACHMENTS },
        agent_settings: DECEMBER_02_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261203.00_p0", {
      projectStore: DECEMBER_03_STORE,
      snapshot: DECEMBER_03_SNAPSHOT,
      voiceConfirmation: DECEMBER_03_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_03_PREVIEW,
      characterVoice: DECEMBER_03_VOICE,
      characterCreate: DECEMBER_03_CREATE,
      projectTitle: { saveEmitter: "Q2a", stateSignal: "state" },
      operations: {
        collection_write: DECEMBER_03_COLLECTION,
        asset_trash_store: DECEMBER_03_TRASH,
        character_bio: DECEMBER_03_BIO,
        agent_chat: DECEMBER_03_AGENT,
        agent_attachments: DECEMBER_03_ATTACHMENTS,
        project_upload: { page: DECEMBER_03_PAGE, media: DECEMBER_03_ATTACHMENTS },
        agent_settings: DECEMBER_03_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261204.02_p0", {
      projectStore: DECEMBER_04_STORE,
      snapshot: DECEMBER_04_SNAPSHOT,
      voiceConfirmation: DECEMBER_04_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_04_PREVIEW,
      characterVoice: DECEMBER_04_VOICE,
      characterCreate: DECEMBER_04_CREATE,
      projectTitle: { saveEmitter: "R5a", stateSignal: "state" },
      operations: {
        collection_write: DECEMBER_04_COLLECTION,
        asset_trash_store: DECEMBER_04_TRASH,
        character_bio: DECEMBER_04_BIO,
        agent_chat: DECEMBER_04_AGENT,
        agent_attachments: DECEMBER_04_ATTACHMENTS,
        project_upload: { page: DECEMBER_04_PAGE, media: DECEMBER_04_ATTACHMENTS },
        agent_settings: DECEMBER_04_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261204.08_p0", {
      projectStore: DECEMBER_04B_STORE,
      snapshot: DECEMBER_04B_SNAPSHOT,
      voiceConfirmation: DECEMBER_04B_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_04B_PREVIEW,
      characterVoice: DECEMBER_04B_VOICE,
      characterCreate: DECEMBER_04B_CREATE,
      projectTitle: { saveEmitter: "z7a", stateSignal: "state" },
      operations: {
        collection_write: DECEMBER_04B_COLLECTION,
        asset_trash_store: DECEMBER_04B_TRASH,
        character_bio: DECEMBER_04B_BIO,
        agent_chat: DECEMBER_04B_AGENT,
        agent_attachments: DECEMBER_04B_ATTACHMENTS,
        project_upload: { page: DECEMBER_04B_PAGE, media: DECEMBER_04B_ATTACHMENTS },
        agent_settings: DECEMBER_04B_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261207.00_p0", {
      projectStore: DECEMBER_07_STORE,
      snapshot: DECEMBER_07_SNAPSHOT,
      voiceConfirmation: DECEMBER_07_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_07_PREVIEW,
      characterVoice: DECEMBER_07_VOICE,
      characterCreate: DECEMBER_07_CREATE,
      projectTitle: { saveEmitter: "z7a", stateSignal: "state" },
      operations: {
        collection_write: DECEMBER_07_COLLECTION,
        asset_trash_store: DECEMBER_07_TRASH,
        character_bio: DECEMBER_07_BIO,
        agent_chat: DECEMBER_07_AGENT,
        agent_attachments: DECEMBER_07_ATTACHMENTS,
        project_upload: { page: DECEMBER_07_PAGE, media: DECEMBER_07_ATTACHMENTS },
        agent_settings: DECEMBER_07_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261207.16_p1", {
      projectStore: DECEMBER_07B_STORE,
      snapshot: DECEMBER_07B_SNAPSHOT,
      voiceConfirmation: DECEMBER_07B_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_07B_PREVIEW,
      characterVoice: DECEMBER_07B_VOICE,
      characterCreate: DECEMBER_07B_CREATE,
      projectTitle: { saveEmitter: "z7a", stateSignal: "state" },
      operations: {
        collection_write: DECEMBER_07B_COLLECTION,
        asset_trash_store: DECEMBER_07B_TRASH,
        character_bio: DECEMBER_07B_BIO,
        agent_chat: DECEMBER_07B_AGENT,
        agent_attachments: DECEMBER_07B_ATTACHMENTS,
        project_upload: { page: DECEMBER_07B_PAGE, media: DECEMBER_07B_ATTACHMENTS },
        agent_settings: DECEMBER_07B_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261208.18_p0", {
      projectStore: DECEMBER_08_STORE,
      snapshot: DECEMBER_07B_SNAPSHOT,
      voiceConfirmation: DECEMBER_07B_VOICE_CONFIRMATION,
      characterPreview: DECEMBER_07B_PREVIEW,
      characterVoice: DECEMBER_07B_VOICE,
      characterCreate: DECEMBER_07B_CREATE,
      projectTitle: { saveEmitter: "z7a", stateSignal: "state" },
      operations: {
        collection_write: { ...DECEMBER_07B_COLLECTION, tileId: "Fc", tileChange: "Ng" },
        asset_trash_store: DECEMBER_07B_TRASH,
        character_bio: { ...DECEMBER_07B_BIO, tileId: "Fc", tileChange: "Ng" },
        agent_chat: DECEMBER_07B_AGENT,
        agent_attachments: DECEMBER_07B_ATTACHMENTS,
        project_upload: { page: DECEMBER_07B_PAGE, media: DECEMBER_07B_ATTACHMENTS },
        agent_settings: DECEMBER_07B_AGENT_SETTINGS
      }
    }]
  ];

  // ts/frontend_builds.ts
  var FRONTEND_OPERATIONS = [
    "agent_chat",
    "agent_attachments",
    "agent_settings",
    "project_upload",
    "collection_write",
    "character_bio",
    "asset_trash_store"
  ];
  var AGENT_SETTINGS_EXPORTS = [
    "projectService",
    "projectKey",
    "modelService",
    "modelKey",
    "fetchModels",
    "serviceTier",
    "locale",
    "modelOptions",
    "defaultModel",
    "selectModel",
    "aspectLabels",
    "videoAspects",
    "imageAspect",
    "videoAspect",
    "request",
    "settings",
    "mask",
    "card",
    "rpc",
    "updateMethod",
    "finish",
    "message",
    "maskPaths",
    "string",
    "strings",
    "enumValue",
    "integer",
    "boolean",
    "setCards",
    "setMemoryEnabled"
  ];
  var AGENT_EXPORTS = [
    "allocate",
    "init",
    "sessionList",
    "readSession",
    "resume",
    "rows",
    "metadata",
    "string",
    "turnType",
    "turns",
    "decode",
    "hydrate",
    "reply",
    "permission",
    "plan",
    "newEnvelope",
    "setContent",
    "mutable",
    "finish",
    "newContent",
    "setParts",
    "newPart",
    "setText",
    "errors",
    "legacyDecision",
    "clearLegacyRequest",
    "oneOf",
    "toolEventType",
    "toolEventGroup",
    "toolResultType",
    "resultItems",
    "structFields",
    "valueString"
  ];
  var AGENT_ATTACHMENT_EXPORTS = [
    "reference",
    "message",
    "text",
    "id",
    "validateFiles",
    "isVideo",
    "mimeType",
    "imageSize",
    "videoInfo",
    "confirmUpload"
  ];
  var MEDIA_UPLOAD_EXPORTS = [
    "id",
    "validateFiles",
    "isVideo",
    "mimeType",
    "imageSize",
    "videoInfo",
    "confirmUpload"
  ];
  var NOVEMBER_17_STORE = {
    storeClass: "VN",
    lifecycle: "Ca",
    destroyed: "Wa",
    projectId: "va",
    tilesService: "na",
    queryClient: "Xa",
    dispatcher: "VI",
    rows: "Bb",
    tileQuery: "RC",
    mutator: "lc",
    errorStream: "Ha",
    componentSlots: ["ha", "Eu", "oa", "ka"],
    lContextView: "Pn",
    scene: { clips: "Tc", history: "tg" }
  };
  var NOVEMBER_18_STORE = {
    storeClass: "jO",
    lifecycle: "Ba",
    destroyed: "Va",
    projectId: "ua",
    tilesService: "ma",
    queryClient: "Wa",
    dispatcher: "sJ",
    rows: "Ab",
    tileQuery: "Ir",
    mutator: "lc",
    errorStream: "Da",
    componentSlots: ["Xg", "ha", "Eu", "oa", "ka"],
    lContextView: "Pn"
  };
  var NOVEMBER_20_STORE = {
    storeClass: "GO",
    lifecycle: "Ba",
    destroyed: "Va",
    projectId: "ua",
    tilesService: "ma",
    queryClient: "Wa",
    dispatcher: "YJ",
    rows: "yb",
    tileQuery: "rs",
    mutator: "ld",
    errorStream: "Da",
    componentSlots: ["fh", "ha", "Ew", "la", "ka"],
    lContextView: "zp",
    scene: { clips: "Uc", history: "Cg" },
    mutations: {
      tileId: "Xc",
      tileChange: "mf",
      sceneWorkflows: "ng",
      sceneCollection: "Dc",
      sceneCreated: "t6a",
      sceneId: "yc",
      trimStart: "dh",
      trimEnd: "ug"
    }
  };
  var NOVEMBER_18_AGENT_SETTINGS = {
    queryClient: "Wa",
    requestClient: "ka",
    exports: {
      projectService: "DN",
      projectKey: "RL",
      modelService: "xN",
      modelKey: "PFb",
      fetchModels: "RFb",
      serviceTier: "pG",
      locale: "lh",
      modelOptions: "xO",
      defaultModel: "rO",
      selectModel: "hZ",
      aspectLabels: "AE",
      videoAspects: "DO",
      imageAspect: "Jlc",
      videoAspect: "Klc",
      request: "Ny",
      settings: "k_",
      mask: "Zq",
      card: "bM",
      rpc: "ax",
      updateMethod: "CDb",
      finish: "ac",
      message: "Sk",
      maskPaths: "Xq",
      string: "pv",
      strings: "rv",
      enumValue: "Ft",
      integer: "nv",
      boolean: "Zs",
      setCards: "csc",
      setMemoryEnabled: "bsc"
    }
  };
  var NOVEMBER_20_AGENT_SETTINGS = {
    queryClient: "Wa",
    requestClient: "ka",
    exports: {
      projectService: "$N",
      projectKey: "pM",
      modelService: "UN",
      modelKey: "wGb",
      fetchModels: "yGb",
      serviceTier: "EG",
      locale: "nh",
      modelOptions: "UO",
      defaultModel: "OO",
      selectModel: "NZ",
      aspectLabels: "NE",
      videoAspects: "$O",
      imageAspect: "rmc",
      videoAspect: "smc",
      request: "$y",
      settings: "Q_",
      mask: "gr",
      card: "AM",
      rpc: "kx",
      updateMethod: "jEb",
      finish: "cc",
      message: "al",
      maskPaths: "er",
      string: "wv",
      strings: "yv",
      enumValue: "Ot",
      integer: "uv",
      boolean: "ht",
      setCards: "Jsc",
      setMemoryEnabled: "Isc"
    },
    wire: {
      metadata: "Kn",
      encode: "Eb",
      methods: {
        NL: "wM",
        PH: "uI",
        QH: "vI",
        rR: "gS",
        sR: "hS",
        Pg: "Vg",
        bz: "rz",
        QY: "NZ",
        ZY: "WZ",
        YN: "HO",
        cO: "KO",
        ML: "vM",
        Ww: "vx",
        xl: "Jl",
        Vl: "tm",
        mB: "MB",
        KH: "pI",
        MH: "rI"
      },
      groups: "yg",
      imageModels: "BI",
      videoModels: "No",
      tierDefaults: "sy",
      families: "jx",
      usages: "Xl",
      modelId: "hg",
      preferredModel: "fda"
    }
  };
  var NOVEMBER_18_AGENT = {
    page: "ku",
    transport: "na",
    injector: "Cb",
    composer: "q3",
    permissions: "Q1",
    questions: "R1",
    project: "ua",
    lifecycle: "Ba",
    destroyed: "Va",
    exports: {
      allocate: "yN",
      init: "b0",
      sessionList: "Kvc",
      readSession: "Svc",
      resume: "Tvc",
      rows: "NZ",
      metadata: "PZ",
      string: "p",
      turnType: "w_",
      turns: "bv",
      decode: "XZ",
      hydrate: "Muc",
      reply: "eCc",
      permission: "yFc",
      plan: "KEc",
      newEnvelope: "B1",
      setContent: "YZ",
      mutable: "Uq",
      finish: "Wq",
      newContent: "wK",
      setParts: "vK",
      newPart: "qK",
      setText: "pK",
      errors: "uE",
      legacyDecision: "xFc",
      clearLegacyRequest: "Nuc",
      oneOf: "nr",
      toolEventType: "lZ",
      toolEventGroup: "nZ",
      toolResultType: "uZ",
      resultItems: "qZ",
      structFields: "hM",
      valueString: "pZ"
    }
  };
  var NOVEMBER_20_AGENT = {
    page: "uu",
    transport: "na",
    injector: "Ab",
    composer: "z3",
    permissions: "f2",
    questions: "g2",
    project: "ua",
    lifecycle: "Ba",
    destroyed: "Va",
    exports: {
      allocate: "VN",
      init: "twc",
      sessionList: "swc",
      readSession: "Bwc",
      resume: "Cwc",
      rows: "s_",
      metadata: "u_",
      string: "p",
      turnType: "b0",
      turns: "lv",
      decode: "C_",
      hydrate: "rvc",
      reply: "hDc",
      permission: "DGc",
      plan: "PFc",
      newEnvelope: "S1",
      setContent: "D_",
      mutable: "br",
      finish: "dr",
      newContent: "TK",
      setParts: "SK",
      newPart: "NK",
      setText: "MK",
      errors: "HE",
      legacyDecision: "CGc",
      clearLegacyRequest: "svc",
      oneOf: "vr",
      toolEventType: "RZ",
      toolEventGroup: "TZ",
      toolResultType: "$Z",
      resultItems: "WZ",
      structFields: "GM",
      valueString: "VZ"
    },
    wire: {
      methods: { stop: "uv", deleteSession: "eM", renameSession: "Z2", clearSession: "eM", permissions: "La", answer: "nB" },
      send: { Oe: "Te", Gn: "Wn", hi: "wi", Aq: "Wq" },
      hydrate: { BF: "hG", hka: "Rla", xe: "Ce" },
      resume: { BF: "hG", TM: "BN" },
      formatTurn: { XJ: "DK", yc: "Ac" },
      permissionRequest: { Ig: "Of" },
      planRequest: { VE: "DF", hi: "wi" },
      planChoice: { aja: "Fka" },
      questionRequest: { Ig: "Of", Qj: "Nj", hi: "wi" },
      answer: { fk: "Lk", VN: "EO", HY: "DZ" },
      session: { Vh: "Jh", xe: "Ce" },
      turn: { Yu: "rv", Tf: "Yf" },
      stream: { Oh: "Ah", Bx: "Sx" },
      user: { Gh: "Nh", Uy: "lz" },
      character: { Nc: "Oc" },
      reply: { Oh: "Ah", ci: "oi", jna: "Uoa" },
      permissionCard: { Vz: "rA", Ls: "Wr" },
      permissionSummary: { qsa: "nua", joa: "Wpa", loa: "Ypa" },
      questionCard: { Qm: "nn", Qj: "Nj", Ls: "Wr" },
      question: { fk: "Lk", dt: "lq", cj: "Yi" },
      option: { zq: "gq", recommended: "eaa" },
      planBlock: "cA",
      plan: { XDa: "lGa", FOa: "mRa" },
      errors: { IC: "mD" }
    }
  };
  var NOVEMBER_18_ATTACHMENTS = {
    store: "Xg",
    tiles: "la",
    tileQuery: "Ir",
    dispatcher: "ie",
    injector: "Cb",
    consent: "PR",
    exports: {
      reference: "vO",
      message: "nAc",
      text: "FI",
      id: "yN",
      validateFiles: "uR",
      isVideo: "sR",
      mimeType: "jTb",
      imageSize: "rR",
      videoInfo: "qTb",
      confirmUpload: "OR"
    },
    fields: {
      character: "Nc",
      text: "Lc",
      references: "nc",
      accepted: "mA",
      errors: "ir",
      duration: "Tt",
      workflow: "hf",
      media: "wh",
      file: "yn",
      date: "kc",
      dimensions: "Ac",
      completion: "sm",
      project: "ua"
    }
  };
  var NOVEMBER_20_ATTACHMENTS = {
    store: "fh",
    tiles: "la",
    tileQuery: "rs",
    dispatcher: "he",
    injector: "Ab",
    consent: "kS",
    exports: {
      reference: "SO",
      message: "jBc",
      text: "QI",
      id: "VN",
      validateFiles: "UR",
      isVideo: "RR",
      mimeType: "OTb",
      imageSize: "QR",
      videoInfo: "UTb",
      confirmUpload: "jS"
    },
    fields: {
      character: "Oc",
      text: "Nc",
      references: "oc",
      accepted: "IA",
      errors: "Ir",
      duration: "pu",
      workflow: "lf",
      media: "Eh",
      file: "Nn",
      date: "lc",
      dimensions: "Bc",
      completion: "Jm",
      project: "ua"
    }
  };
  var NOVEMBER_20_SNAPSHOT = {
    tile: { trashed: "Cb", parentCollection: "Dc" },
    trim: { mediaStart: "Jc", mediaEnd: "Pc", clipStart: "Ji", clipEnd: "Ci", clipDuration: "nc" },
    media: {
      container: "Kb",
      url: "kc",
      status: "od",
      error: "Bf",
      dimensions: "Bc",
      duration: "Cf",
      date: "lc",
      uploaded: "vp",
      uploadSource: "QE"
    },
    character: {
      entity: "Rc",
      looks: "Ng",
      previewMediaId: "Kd",
      entityInfoField: 4,
      characterInfoField: 3,
      audioReferencesField: 2,
      presetVoiceField: 2,
      customVoiceField: 1,
      notesField: 3
    },
    tileTypes: {
      collection: "COLLECTION",
      assets: ["IMAGE", "VIDEO", "SCENE", "CHARACTER"],
      ignored: ["TEXT_TILE", "CUSTOM"]
    },
    credits: {
      service: "EG",
      total: "Ts",
      query: "query",
      balanceMethod: "YR"
    }
  };
  var LEGACY_CHARACTER_PREVIEW = {
    lifecycle: "Ca",
    destroyed: "Va",
    upload: "JR",
    marker: "Si",
    portrait: "ka",
    body: "ma",
    source: "psa",
    busy: "zy",
    footerBusy: "Th",
    pickerAssets: "Hi",
    pickerSelect: "Sla"
  };
  var LEGACY_CHARACTER_VOICE = {
    lifecycle: "Ca",
    destroyed: "Va",
    voiceMap: "bW",
    selectedVoice: "zZ",
    selectedRecord: "Kna",
    changeEmitter: "p$",
    busy: "yb",
    emptyMap: false
  };
  var LEGACY_CHARACTER_CREATE = {
    lifecycle: "Ca",
    destroyed: "Va",
    entityKinds: ["A3", "AW"],
    collections: ["tb", "ub"],
    completions: ["De", "ve"],
    created: ["MF", "II"]
  };
  var LEGACY_PROJECT_TITLE = { saveEmitter: "tJa", stateSignal: "state" };
  var VERIFIED_BUILDS = new Map([
    ["boq_labs-ai-sandbox-frontend_20261117.10_p0", {
      legacy: true,
      projectStore: NOVEMBER_17_STORE,
      characterCreate: { ...LEGACY_CHARACTER_CREATE, lifecycle: "Ca", destroyed: "Wa" },
      operations: {
        collection_write: { tileId: "Uc", tileChange: "df", moveTarget: "Sj", moveTiles: "Bb" },
        asset_trash_store: {
          entries: "Kv",
          tile: "Oa",
          trashed: "Ab",
          date: "jc",
          destination: "Dm",
          sceneWorkflows: "qg"
        },
        character_bio: { tileId: "Uc", tileChange: "df", notes: "mx" }
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261118.14_p0", {
      projectStore: NOVEMBER_18_STORE,
      characterCreate: { ...LEGACY_CHARACTER_CREATE, lifecycle: "Ba", destroyed: "Va" },
      characterVoice: { ...LEGACY_CHARACTER_VOICE, lifecycle: "Ba", destroyed: "Va" },
      operations: {
        collection_write: { tileId: "Vc", tileChange: "jf", moveTarget: "Wj", moveTiles: "Ab" },
        asset_trash_store: {
          entries: "Yv",
          tile: "Ia",
          trashed: "Bb",
          date: "Yb",
          destination: "Km",
          sceneWorkflows: "Gj"
        },
        character_bio: { tileId: "Vc", tileChange: "jf", notes: "Jx" },
        agent_chat: NOVEMBER_18_AGENT,
        agent_attachments: NOVEMBER_18_ATTACHMENTS,
        project_upload: { page: NOVEMBER_18_AGENT, media: NOVEMBER_18_ATTACHMENTS },
        agent_settings: NOVEMBER_18_AGENT_SETTINGS
      }
    }],
    ["boq_labs-ai-sandbox-frontend_20261120.00_p0", {
      projectStore: NOVEMBER_20_STORE,
      snapshot: NOVEMBER_20_SNAPSHOT,
      voiceConfirmation: {
        editor: "qu",
        entityQuery: "ma",
        savedVoice: "Xjb",
        selectedVoice: "A3",
        previewSaved: "MK",
        pickerSelection: "Qn"
      },
      characterPreview: {
        lifecycle: "Ba",
        destroyed: "Va",
        upload: "NV",
        marker: "hh",
        portrait: "ka",
        body: "ma",
        source: "Gza",
        busy: "mB",
        footerBusy: "Zh",
        pickerAssets: "xZ",
        pickerSelect: "Qda"
      },
      characterVoice: {
        lifecycle: "Ba",
        destroyed: "Va",
        voiceMap: "o_",
        selectedVoice: "A3",
        selectedRecord: "Pua",
        changeEmitter: "Pea",
        busy: "yb",
        emptyMap: true
      },
      characterCreate: {
        lifecycle: "Ba",
        destroyed: "Va",
        entityKinds: ["pM"],
        collections: ["tb", "ub"],
        completions: ["De", "ve"],
        created: ["NH"]
      },
      projectTitle: { saveEmitter: "HSa", stateSignal: "state" },
      operations: {
        collection_write: {
          tileId: "Xc",
          tileChange: "mf",
          moveTarget: "mk",
          moveTiles: "yb",
          deleteCollections: "mu"
        },
        asset_trash_store: {
          entries: "tw",
          tile: "Ia",
          trashed: "Cb",
          date: "Xb",
          destination: "hn",
          sceneWorkflows: "Dj"
        },
        character_bio: { tileId: "Xc", tileChange: "mf", notes: "Zx" },
        agent_chat: NOVEMBER_20_AGENT,
        agent_attachments: NOVEMBER_20_ATTACHMENTS,
        project_upload: { page: NOVEMBER_20_AGENT, media: NOVEMBER_20_ATTACHMENTS },
        agent_settings: NOVEMBER_20_AGENT_SETTINGS
      }
    }],
    ...RECENT_BUILDS
  ]);
  function readBuildLabel() {
    const label = window.WIZ_global_data?.cfb2h;
    return typeof label === "string" ? label.trim() || null : null;
  }
  // solas: builds variantes (ex.: 20261207.16_p2) reaproveitam o formato verificado mais próximo
  // cujo storeClass exista de fato na página.
  var solasBuildAlias = /* @__PURE__ */ new Map();
  // solas: formato derivado estruturalmente da página quando o build é novo (ver solasAutoDerive).
  var solasAutoFormat = /* @__PURE__ */ new Map();
  function frontendBuild(label) {
    if (label === null) return void 0;
    const exact = VERIFIED_BUILDS.get(label);
    if (exact) return exact;
    if (solasAutoFormat.has(label)) return solasAutoFormat.get(label);
    if (solasBuildAlias.has(label)) return solasBuildAlias.get(label);
    const fe = (() => { try { return window.default_AiSandboxAngularFrontend; } catch { return null; } })();
    if (!fe) return void 0;
    const day = (/_(\d{8})\./.exec(label) || [])[1] || "";
    const keys = [...VERIFIED_BUILDS.keys()].sort().reverse();
    const ordered = [...keys.filter((k) => day && k.includes("_" + day + ".")), ...keys];
    let found;
    for (const k of ordered) {
      const b = VERIFIED_BUILDS.get(k);
      const cls = b?.projectStore?.storeClass;
      if (cls && typeof Object.getOwnPropertyDescriptor(fe, cls)?.value === "function") { found = b; break; }
    }
    if (found) solasBuildAlias.set(label, found);
    return found;
  }
  function activeProjectStoreFormat() {
    return frontendBuild(readBuildLabel())?.projectStore;
  }
  function withMutationAliases(payload) {
    const build = frontendBuild(readBuildLabel());
    const format = build?.projectStore.mutations;
    if (payload.type === "single_tile" && payload.Ve && typeof payload.Ve === "object") {
      const change = payload.Ve;
      if (format) {
        const native = change.type === "set_video_trim_seconds" ? {
          ...change,
          [format.trimStart]: change.Cg,
          [format.trimEnd]: change.Rf
        } : change;
        return { ...payload, [format.tileId]: payload.Xc ?? payload.Uc, [format.tileChange]: native };
      }
      const collectionWrite = build?.operations.collection_write;
      if (collectionWrite) {
        return {
          ...payload,
          [collectionWrite.tileId]: payload.Xc ?? payload.Uc,
          [collectionWrite.tileChange]: change
        };
      }
      return payload;
    }
    if (format && payload.type === "create_scene") {
      return { ...payload, [format.sceneWorkflows]: payload.rg, [format.sceneCollection]: payload.Fc };
    }
    if (format && payload.type === "add_workflows_to_scene") {
      return { ...payload, [format.sceneId]: payload.Lc, [format.sceneWorkflows]: payload.rg };
    }
    return payload;
  }
  function characterPreviewFormat() {
    return frontendBuild(readBuildLabel())?.characterPreview ?? LEGACY_CHARACTER_PREVIEW;
  }
  function characterVoiceFormat() {
    return frontendBuild(readBuildLabel())?.characterVoice ?? LEGACY_CHARACTER_VOICE;
  }
  function characterCreateFormat() {
    return frontendBuild(readBuildLabel())?.characterCreate ?? LEGACY_CHARACTER_CREATE;
  }
  function projectTitleFormat() {
    return frontendBuild(readBuildLabel())?.projectTitle ?? LEGACY_PROJECT_TITLE;
  }
  function uploadMediaFields() {
    const media = snapshotFormat()?.media;
    return { uploaded: media?.uploaded ?? "vp", uploadSource: media?.uploadSource ?? "QE" };
  }
  function snapshotFormat() {
    return frontendBuild(readBuildLabel())?.snapshot;
  }

  // ts/state.ts
  var runtimeState = {
    ngLViewMap: null,
    projectId: null,
    routePath: null,
    store: null,
    mediaInfoCache: /* @__PURE__ */ new Map(),
    promptState: null
  };
  function clearStore() {
    runtimeState.projectId = null;
    runtimeState.routePath = null;
    runtimeState.store = null;
  }

  // ts/asset_ops.ts
  async function assetOps(action, id, extra) {
    if (action !== "rename") return { ok: false, err: "unknown_asset_action" };
    if (!activeProjectStoreFormat()) {
      clearStore();
      return { ok: false, err: "unsupported_front_end" };
    }
    const helper = runtimeState.store;
    if (!helper || !helper.isCurrent()) {
      if (helper) clearStore();
      return { ok: false, err: "store_not_bound" };
    }
    if (!helper.isReady()) {
      return { ok: false, err: "store_loading" };
    }
    const tileMap2 = helper.getTileMap();
    if (!(tileMap2 instanceof Map)) {
      return { ok: false, err: "store_not_bound" };
    }
    const tile = tileMap2.get(id);
    if (String(tile?.type || "").toUpperCase() === "COLLECTION") {
      return { ok: false, err: "collection_path_required" };
    }
    const newName = String(extra?.name ?? "");
    if (extra?.resetOld && tile) {
      try {
        tile.displayName = `__tmp_${Date.now()}`;
      } catch {
      }
    }
    try {
      if (helper.rename) {
        await helper.rename(id, newName);
      } else if (helper.mutate) {
        await helper.mutate({
          type: "single_tile",
          Xc: id,
          Uc: id,
          Ve: { type: "set_display_name", displayName: newName }
        });
      } else {
        return { ok: false, err: "rename_method_missing" };
      }
    } catch (err) {
      return {
        ok: false,
        err: err instanceof Error ? err.message : String(err ?? "rename_failed")
      };
    }
    return { ok: true };
  }

  // ts/dom.ts
  function readMediaField(o, key) {
    if (!o || typeof o !== "object") return void 0;
    try {
      return Reflect.get(o, key);
    } catch {
      return void 0;
    }
  }
  function asHttpOrDataUrl(v) {
    return typeof v === "string" && /^(?:https?:|blob:|data:)/i.test(v) ? v : null;
  }
  function readMediaUrl(source, videoOnly = false) {
    if (!source || typeof source !== "object") return null;
    if (videoOnly) {
      return asHttpOrDataUrl(readMediaField(source, "Bd")) || asHttpOrDataUrl(readMediaField(source, "uA")) || asHttpOrDataUrl(readMediaField(source, "videoUrl")) || null;
    }
    const mappedKey = snapshotFormat()?.media.url;
    const mapped = mappedKey ? asHttpOrDataUrl(readMediaField(source, mappedKey)) : null;
    if (mapped) return mapped;
    const kc = asHttpOrDataUrl(readMediaField(source, "kc"));
    if (kc) return kc;
    return asHttpOrDataUrl(readMediaField(source, "Bd")) || asHttpOrDataUrl(readMediaField(source, "uA")) || asHttpOrDataUrl(readMediaField(source, "Wb")) || asHttpOrDataUrl(readMediaField(source, "fifeUrl")) || asHttpOrDataUrl(readMediaField(source, "imageUrl")) || asHttpOrDataUrl(readMediaField(source, "videoUrl")) || asHttpOrDataUrl(readMediaField(source, "mediaUrl")) || asHttpOrDataUrl(readMediaField(source, "url")) || solasScanUrl(source);
  }
  // solas: nomes minificados mudam a cada build; acha a URL da mídia pela forma do valor.
  function solasScanUrl(source) {
    let any = null;
    try {
      for (const v of Object.values(source)) {
        if (typeof v !== "string" || !/^https?:\/\//i.test(v)) continue;
        if (/flow-content\.google|googleusercontent\.com|storage\.googleapis\.com|\/image\/|\/video\//i.test(v)) return v;
        any ??= v;
      }
    } catch {}
    return any;
  }
  function solasAnyDate(o) {
    try {
      for (const v of Object.values(o)) if (v instanceof Date) return v;
    } catch {}
    return void 0;
  }
  function isNonAssetTileType(type) {
    if (typeof type !== "string" || !type) return false;
    const upper = type.toUpperCase();
    if (["FAILED_ASSET", "AUDIO", "MUSIC", "VOICE"].includes(upper)) return false;
    if (upper === "TEXT_TILE" || upper === "CUSTOM") return true;
    const tileTypes = snapshotFormat()?.tileTypes;
    if (!tileTypes) return false;
    if (tileTypes.ignored.includes(upper)) return true;
    return upper !== tileTypes.collection && !tileTypes.assets.includes(upper);
  }
  var VIDEO_SHORT_EDGE = { 1: 720, 2: 1080, 3: 2160, 4: 360 };
  function videoDimensions(resolution, aspectRatio) {
    if (typeof resolution !== "number" || typeof aspectRatio !== "number" || !(aspectRatio > 0)) {
      return null;
    }
    const edge = VIDEO_SHORT_EDGE[resolution];
    if (!edge) return null;
    return aspectRatio >= 1 ? { width: Math.round(edge * aspectRatio), height: edge } : { width: edge, height: Math.round(edge / aspectRatio) };
  }
  function hasDimensions(d) {
    return Boolean(d && typeof d.width === "number" && d.width > 0 && typeof d.height === "number" && d.height > 0);
  }
  var MEDIA_STATUSES = /* @__PURE__ */ new Set(["success", "pending", "scheduled", "failed", "canceled"]);
  function ownEntries(o) {
    return Object.entries(o);
  }
  function findDimensions(m) {
    for (const [, v] of ownEntries(m)) {
      if (!v || typeof v !== "object" || Array.isArray(v)) continue;
      const d = v;
      if (Object.keys(d).length === 2 && typeof d.width === "number" && typeof d.height === "number") {
        return d;
      }
    }
    return void 0;
  }
  function findStatus(m) {
    for (const [, v] of ownEntries(m)) {
      if (typeof v === "string" && MEDIA_STATUSES.has(v.toLowerCase())) return v;
    }
    return void 0;
  }
  function legacyMedia(m) {
    if (!m || typeof m !== "object") return m;
    const mediaFmt = snapshotFormat()?.media;
    const statusKeyIsZc = !mediaFmt || mediaFmt.status === "Zc";
    if (statusKeyIsZc && m.Zc !== void 0 && m.tc !== void 0) return m;
    const raw = m;
    const mappedDims = mediaFmt ? readMediaField(m, mediaFmt.dimensions) : void 0;
    const found = mappedDims ?? m.tc ?? m.xc ?? findDimensions(m);
    const dims = hasDimensions(found) ? found : videoDimensions(m.resolution, m.aspectRatio) ?? found;
    const mappedDuration = mediaFmt && m.resolution !== void 0 ? readMediaField(m, mediaFmt.duration) : void 0;
    const duration = typeof mappedDuration === "number" ? mappedDuration : typeof m.xf === "number" ? m.xf : m.resolution !== void 0 && typeof raw.Cf === "number" ? raw.Cf : void 0;
    const created = [
      mediaFmt ? readMediaField(m, mediaFmt.date) : void 0,
      m.hc,
      m.kc,
      raw.lc,
      solasAnyDate(m)
    ].find((v) => v instanceof Date);
    const mappedStatus = mediaFmt ? readMediaField(m, mediaFmt.status) : void 0;
    const mappedError = mediaFmt ? readMediaField(m, mediaFmt.error) : void 0;
    const urlKeyIsTc = mediaFmt?.url === "tc";
    const size = dims && hasDimensions(dims) ? { width: dims.width, height: dims.height } : {};
    return {
      ...m,
      ...urlKeyIsTc ? size : {},
      Zc: (typeof mappedStatus === "string" ? mappedStatus : void 0) ?? (statusKeyIsZc ? m.Zc : void 0) ?? m.od ?? findStatus(m),
      tc: urlKeyIsTc ? m.tc : dims,
      nf: solasMediaError(m, mappedError, (typeof mappedStatus === "string" ? mappedStatus : void 0) ?? (statusKeyIsZc ? m.Zc : void 0) ?? m.od ?? findStatus(m)),
      Lf: m.Lf ?? duration,
      hc: m.hc ?? created
    };
  }
  function solasMediaError(m, mappedError, status) {
    const err = mappedError ?? m.nf ?? m.Bf;
    if (err == null || err === "") return void 0;
    const st = typeof status === "string" ? status.toLowerCase() : "";
    // em builds novos o campo antigo de erro pode ser outro dado (ex.: nível de "thinking")
    if (st && st !== "failed" && st !== "canceled") return void 0;
    return err;
  }
  function isMediaObject(v) {
    return Boolean(v && typeof v === "object" && !Array.isArray(v) && !(v instanceof Map) && !(v instanceof Date));
  }
  function findMediaContainer(t) {
    const mappedKey = snapshotFormat()?.media.container;
    const mapped = mappedKey ? readMediaField(t, mappedKey) : void 0;
    if (mappedKey && isMediaObject(mapped)) return [mappedKey, mapped];
    for (const key of ["Fb", "Eb"]) {
      const value = readMediaField(t, key);
      if (isMediaObject(value)) return [key, value];
    }
    for (const [key, v] of ownEntries(t)) {
      if (!isMediaObject(v)) continue;
      if (typeof readMediaField(v, "id") === "string" && typeof readMediaField(v, "workflowId") === "string") {
        return [key, v];
      }
    }
    return void 0;
  }
  function legacyTile(t) {
    if (!t || typeof t !== "object") return t;
    const raw = t;
    const legacy = raw.Fb;
    if (isMediaObject(legacy) && legacy.Zc !== void 0) return t;
    const mediaFmt = snapshotFormat()?.media;
    const media = findMediaContainer(t)?.[1];
    if (!media && legacy === void 0) return t;
    const created = [
      mediaFmt ? readMediaField(t, mediaFmt.date) : void 0,
      t.hc,
      t.kc,
      raw.lc
    ].find((v) => v instanceof Date);
    return { ...t, Fb: legacyMedia(media), hc: t.hc ?? created };
  }
  function createdIso(source) {
    const mapped = snapshotFormat()?.media.date;
    const candidates = [mapped ? readMediaField(source, mapped) : void 0, readMediaField(source, "hc"), source && typeof source === "object" ? solasAnyDate(source) : void 0];
    for (const value of candidates) {
      if (value instanceof Date) return value.toISOString();
    }
    const hc = readMediaField(source, "hc");
    if (typeof hc === "string" && hc && !/^(?:https?|data):/i.test(hc)) return hc;
    return null;
  }
  function parentCollectionId(tile) {
    const mapped = snapshotFormat()?.tile.parentCollection;
    if (mapped) {
      const value = readMediaField(tile, mapped);
      return typeof value === "string" && value ? value : null;
    }
    if (typeof tile.Dc === "string" && tile.Dc) return tile.Dc;
    return typeof tile.Cc === "string" && tile.Cc ? tile.Cc : null;
  }
  function collectionIdOf(t, isCollectionId) {
    if (!t || typeof t !== "object") return null;
    const parent = parentCollectionId(t);
    if (parent && isCollectionId(parent)) return parent;
    if (t.Fc) return String(t.Fc);
    for (const [k, v] of ownEntries(t)) {
      if (k === "id" || typeof v !== "string" || v === "") continue;
      if (isCollectionId(v)) return v;
    }
    return null;
  }
  function isTrashedTile(t) {
    const mapped = snapshotFormat()?.tile.trashed;
    if (mapped) return readMediaField(t, mapped) === true;
    return t.trashed === true || t.isTrashed === true || t.Cb === true || t.Bb === true || t.yb === true || t.Ab === true;
  }
  function characterLooksOf(t) {
    if (!t || typeof t !== "object") return null;
    const looksKey = snapshotFormat()?.character.looks;
    const mapped = looksKey ? readMediaField(t, looksKey) : void 0;
    if (mapped instanceof Map) return mapped;
    if (t.oi instanceof Map) return t.oi;
    for (const [, v] of ownEntries(t)) {
      if (!(v instanceof Map) || v.size === 0) continue;
      const first = v.values().next().value;
      if (first && typeof first === "object" && ("primaryMediaId" in first || "history" in first)) {
        return v;
      }
    }
    return null;
  }
  function characterLookMedia(t) {
    if (!t || typeof t !== "object") return { url: null, primaryMediaId: null };
    const charFmt = snapshotFormat()?.character;
    const previewRaw = (charFmt ? readMediaField(t, charFmt.previewMediaId) : void 0) ?? t.Kd;
    const directPreviewUrl = asHttpOrDataUrl(previewRaw);
    const preferredId = !directPreviewUrl && typeof previewRaw === "string" && previewRaw.trim() ? previewRaw.trim() : null;
    let firstPrimaryId = null;
    let preferredUrl = null;
    let fallbackUrl = directPreviewUrl || asHttpOrDataUrl(t.ue);
    const looks = characterLooksOf(t);
    if (looks) {
      for (const entry of looks.values()) {
        if (!entry) continue;
        const entryPrimary = entry.primaryMediaId != null ? String(entry.primaryMediaId) : null;
        if (!firstPrimaryId && entryPrimary) firstPrimaryId = entryPrimary;
        const history = Array.isArray(entry.history) ? entry.history : [];
        if (preferredId && !preferredUrl) {
          const match = history.find((h) => h && String(h.id ?? "") === preferredId);
          preferredUrl = readMediaUrl(match) || readMediaUrl(match?.media);
        }
        if (!fallbackUrl) {
          const primaryItem = entryPrimary ? history.find((h) => h && String(h.id ?? "") === entryPrimary) : void 0;
          fallbackUrl = readMediaUrl(primaryItem) || readMediaUrl(primaryItem?.media) || readMediaUrl(entry) || readMediaUrl(entry.media);
          if (!fallbackUrl) {
            for (const h of history) {
              fallbackUrl = readMediaUrl(h) || readMediaUrl(h?.media);
              if (fallbackUrl) break;
            }
          }
        }
      }
    }
    return {
      url: preferredId ? preferredUrl : fallbackUrl,
      primaryMediaId: preferredId || firstPrimaryId
    };
  }
  function delay(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }
  function elText(el) {
    if (!el) return "";
    const htmlEl = el;
    return (htmlEl.innerText ?? el.textContent ?? "").trim();
  }
  function isDisabledProp(el) {
    return Boolean(el.disabled);
  }
  function isVisibleEnabled(el) {
    return Boolean(
      el instanceof HTMLElement && !isDisabledProp(el) && el.getAttribute("aria-disabled") !== "true" && el.getClientRects().length > 0
    );
  }
  function setNativeValue(el, value, withBlur = false) {
    const proto = el.tagName === "TEXTAREA" ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    const setter = Object.getOwnPropertyDescriptor(proto, "value")?.set;
    if (setter) setter.call(el, value);
    else el.value = value;
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    if (withBlur) {
      el.dispatchEvent(new Event("blur", { bubbles: true }));
    }
  }
  function findSnackbarMatch(regex) {
    for (const el of document.querySelectorAll(
      "flow-snackbar, simple-snack-bar, mat-snack-bar-container, [matsnackbarlabel]"
    )) {
      const text = elText(el);
      if (text && regex.test(text)) {
        const bar = el.closest("flow-snackbar, simple-snack-bar, mat-snack-bar-container") || el;
        return { text, bar };
      }
    }
    return null;
  }
  async function hoverProbe(elements, enterPauseMs = 25) {
    for (const el of elements) {
      const rect = el.getBoundingClientRect();
      const cx = rect.left + Math.min(24, Math.max(2, rect.width / 2));
      const cy = rect.top + Math.min(24, Math.max(2, rect.height / 2));
      for (const ev of [
        new PointerEvent("pointerenter", {
          bubbles: false,
          clientX: cx,
          clientY: cy
        }),
        new PointerEvent("pointermove", {
          bubbles: true,
          clientX: cx,
          clientY: cy
        }),
        new MouseEvent("mouseenter", {
          bubbles: false,
          clientX: cx,
          clientY: cy
        })
      ]) {
        el.dispatchEvent(ev);
      }
    }
    await delay(enterPauseMs);
    for (const el of elements) {
      for (const ev of [
        new PointerEvent("pointerleave", { bubbles: false }),
        new MouseEvent("mouseleave", { bubbles: false })
      ]) {
        el.dispatchEvent(ev);
      }
    }
    await delay(25);
  }
  function clickButtonByRegex(regex, root = document) {
    const els = Array.from(
      root.querySelectorAll('button, flow-button, a, [role="button"], [role="menuitem"]')
    );
    const hit = els.find((el) => {
      if (!isVisibleEnabled(el)) return false;
      const aria = (el.getAttribute("aria-label") || el.getAttribute("title") || "").trim();
      const raw = elText(el);
      if (/create tool|create with google flow|new project/i.test(`${aria} ${raw}`)) {
        return false;
      }
      const tail = raw.split(/\r?\n/).map((s) => s.trim()).filter(Boolean).pop() || "";
      return regex.test(aria) || regex.test(raw) || regex.test(tail);
    });
    if (hit) {
      const inner = hit.tagName === "FLOW-BUTTON" ? hit.querySelector("button") : null;
      const target = inner instanceof HTMLElement ? inner : hit;
      target.click();
      return true;
    }
    return false;
  }
  async function dismissOverlay() {
    document.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Escape",
        code: "Escape",
        keyCode: 27,
        which: 27,
        bubbles: true,
        cancelable: true
      })
    );
    await delay(100);
    const backdrop = document.querySelector(".cdk-overlay-backdrop");
    if (backdrop instanceof HTMLElement) {
      backdrop.click();
      await delay(120);
    }
  }
  var SIGNED_QUERY_KEYS = /* @__PURE__ */ new Set([
    "signature",
    "googleaccessid",
    "x-goog-signature",
    "x-goog-algorithm",
    "x-goog-credential",
    "x-goog-date",
    "x-goog-expires",
    "x-goog-signedheaders"
  ]);
  function fifeEnv() {
    const wiz = window.WIZ_global_data || {};
    const wizStr = typeof wiz.TSDtV === "string" ? wiz.TSDtV : "";
    const hostMatch = /\[45814675,null,null,null,"([^"]+)"/.exec(wizStr);
    const locHost = String(location.hostname || "").toLowerCase();
    const fifeHost = hostMatch && hostMatch[1] || (locHost.endsWith(".google.com") || locHost.endsWith(".google") ? locHost : "flow.google.com");
    const pathUserMatch = /^\/u\/(\d+)(?:\/|$)/.exec(location.pathname || "");
    const searchUser = new URLSearchParams(location.search).get("authuser");
    const authuser = pathUserMatch && pathUserMatch[1] !== "0" ? pathUserMatch[1] : searchUser && searchUser !== "0" ? searchUser : null;
    const isSignedCdnHost = (parsed) => {
      const host = parsed.hostname.toLowerCase();
      if (host === "storage.googleapis.com" || host.endsWith(".storage.googleapis.com") || host === "flow-content.google" || host.endsWith(".flow-content.google") || host === "labs-flow.dev" || host.endsWith(".labs-flow.dev") || host === "video-downloads.googleusercontent.com" || host.endsWith(".video-downloads.googleusercontent.com")) {
        return true;
      }
      for (const key of parsed.searchParams.keys()) {
        if (SIGNED_QUERY_KEYS.has(key.toLowerCase())) {
          return true;
        }
      }
      return false;
    };
    return { fifeHost, authuser, isSignedCdnHost };
  }
  function cleanMediaId(value) {
    return typeof value === "string" ? value.replace(/^media\//, "") : "";
  }
  function fifeBase(u) {
    const s = String(u || "").trim();
    return s ? s.split("?")[0].split("=")[0] : "";
  }
  function normalizeFlowMediaUrl(u, kind = "image", env = fifeEnv()) {
    if (typeof u !== "string" || !/^https?:\/\//i.test(u)) return u;
    try {
      const parsed = new URL(u);
      const host = parsed.hostname.toLowerCase();
      const fifeHost = env.fifeHost || "flow.google.com";
      if (env.isSignedCdnHost(parsed) || parsed.pathname === "/" || parsed.pathname === "") {
        return u;
      }
      if (host.endsWith(".googleusercontent.com") || host.endsWith(".fife.usercontent.google.com") || host === "flow.google.com" || host === fifeHost.toLowerCase()) {
        parsed.hostname = fifeHost;
        if (kind === "video" && !/=[^/]+$/.test(parsed.pathname)) {
          parsed.pathname = `${parsed.pathname}=mm,22,15`;
        }
        if (env.authuser) {
          parsed.searchParams.set("authuser", env.authuser);
        }
        return parsed.toString();
      }
      return u;
    } catch {
      return u;
    }
  }
  function pickTileUrl(tile) {
    const t = legacyTile(tile);
    if (!t) return null;
    const kind = String(t.type ?? "").toUpperCase() === "VIDEO" ? "video" : "image";
    const videoUrl = kind === "video" ? readMediaUrl(t.Fb, true) || readMediaUrl(t, true) || readMediaUrl(t.fb, true) : null;
    const raw = videoUrl || readMediaUrl(t.Fb) || readMediaUrl(t) || readMediaUrl(t.fb) || characterLookMedia(t).url || asHttpOrDataUrl(t.ue) || null;
    return raw ? normalizeFlowMediaUrl(raw, kind) : null;
  }
  function videoTrimBounds(rawTile) {
    const t = legacyTile(rawTile);
    if (!t) return { start: null, end: null };
    const isVideo = String(t.type ?? "VIDEO").toUpperCase() === "VIDEO";
    const trim = snapshotFormat()?.trim;
    if (trim) {
      const start2 = isVideo ? readMediaField(t.Fb, trim.mediaStart) : void 0;
      const end2 = isVideo ? readMediaField(t.Fb, trim.mediaEnd) : void 0;
      return {
        start: typeof start2 === "number" ? start2 : null,
        end: typeof end2 === "number" ? end2 : null
      };
    }
    const start = isVideo && typeof t.Fb?.Jc === "number" ? t.Fb.Jc : typeof t.trimStartSeconds === "number" ? t.trimStartSeconds : typeof t.Fb?.Ac === "number" ? t.Fb.Ac : typeof t.Ac === "number" ? t.Ac : typeof t.Cg === "number" ? t.Cg : typeof t.Fb?.Cg === "number" ? t.Fb.Cg : null;
    const end = isVideo && typeof t.Fb?.Pc === "number" ? t.Fb.Pc : typeof t.trimEndSeconds === "number" ? t.trimEndSeconds : typeof t.Fb?.Ic === "number" ? t.Fb.Ic : typeof t.Ic === "number" ? t.Ic : typeof t.Rf === "number" ? t.Rf : typeof t.Fb?.Rf === "number" ? t.Fb.Rf : null;
    return { start, end };
  }

  // ts/angular.ts
  function readOwn(obj, key) {
    if (!obj || typeof obj !== "object") return void 0;
    try {
      return Reflect.get(obj, key);
    } catch {
      return void 0;
    }
  }
  function isLiveLView(lv) {
    return Array.isArray(lv) && (!(lv[0] instanceof Node) || lv[0].isConnected);
  }
  function isNgLViewMap(m) {
    try {
      if (!(m instanceof Map) || m.size === 0) return false;
      for (const [k, v] of m.entries()) {
        return typeof k === "number" && Array.isArray(v) && v[19] === k;
      }
    } catch {
      return false;
    }
    return false;
  }
  function bindAngularViews(maps, selector) {
    for (const host of document.querySelectorAll(selector)) {
      const context = readOwn(host, "__ngContext__");
      if (typeof context !== "number") continue;
      const views = maps.find(
        (map) => isNgLViewMap(map) && isLiveLView(map.get(context))
      );
      if (views) {
        runtimeState.ngLViewMap = views;
        return true;
      }
    }
    return false;
  }
  function resolveLView(elOrCtx) {
    const ctxObj = elOrCtx && typeof elOrCtx === "object" ? elOrCtx : null;
    const raw = ctxObj && "__ngContext__" in ctxObj ? ctxObj.__ngContext__ : elOrCtx;
    if (Array.isArray(raw)) return raw;
    if (typeof raw === "number") {
      return runtimeState.ngLViewMap instanceof Map ? runtimeState.ngLViewMap.get(raw) || null : null;
    }
    if (raw && typeof raw === "object") {
      const lView = readOwn(raw, "lView");
      if (Array.isArray(lView)) return lView;
      const contextField = frontendBuild(readBuildLabel())?.projectStore.lContextView;
      const verifiedView = contextField ? readOwn(raw, contextField) : void 0;
      return Array.isArray(verifiedView) ? verifiedView : null;
    }
    return null;
  }
  var mapObservers = /* @__PURE__ */ new Set();
  var restoreMapMethods;
  function startMapCapture(observe) {
    const observer = (...args) => observe(...args);
    if (mapObservers.size === 0) {
      const originalSet = Map.prototype.set;
      const originalGet = Map.prototype.get;
      Map.prototype.set = function(key, value) {
        const result = originalSet.call(this, key, value);
        for (const active of mapObservers) active(this, key, value, true);
        return result;
      };
      Map.prototype.get = function(key) {
        const value = originalGet.call(this, key);
        for (const active of mapObservers) active(this, key, value, false);
        return value;
      };
      restoreMapMethods = () => {
        Map.prototype.set = originalSet;
        Map.prototype.get = originalGet;
      };
    }
    mapObservers.add(observer);
    return () => {
      mapObservers.delete(observer);
      if (mapObservers.size === 0) {
        restoreMapMethods?.();
        restoreMapMethods = void 0;
      }
    };
  }
  async function withMapCapture(observe, runAsync) {
    const stop = startMapCapture(observe);
    try {
      return await runAsync();
    } finally {
      stop();
    }
  }
  function withLViewMapCapture(runAsync, visit) {
    return withMapCapture((map, key, value, write) => {
      if ((write || !(runtimeState.ngLViewMap instanceof Map)) && typeof key === "number" && Array.isArray(value) && value[19] === key) {
        runtimeState.ngLViewMap = map;
      }
      visit?.(map, value);
    }, runAsync);
  }
  var routerQueryParamKeys = /* @__PURE__ */ new WeakMap();
  function flowQueryParams(search = location.search) {
    const params = { hl: "en" };
    const authuser = new URLSearchParams(search).get("authuser")?.trim();
    if (authuser) {
      params.authuser = authuser;
    }
    return params;
  }
  function activeProjectPrefix() {
    const path = location.pathname || "";
    const projectIdx = path.indexOf("/project/");
    if (projectIdx >= 0) {
      return path.slice(0, projectIdx).replace(/\/+$/, "");
    }
    const baseHref = document.head?.querySelector("base")?.getAttribute("href");
    if (baseHref) {
      try {
        const basePath = new URL(baseHref, location.origin).pathname.replace(/\/+$/, "");
        if (basePath && (path === basePath || path.startsWith(`${basePath}/`))) {
          return basePath;
        }
      } catch {
      }
    }
    const segs = path.split("/").filter(Boolean);
    const prefixSegs = [];
    let i = 0;
    while (i < segs.length) {
      if (segs[i] === "fx" && segs[i + 1] === "tools" && segs[i + 2] === "flow") {
        prefixSegs.push("fx", "tools", "flow");
        i += 3;
      } else if (segs[i] === "u" && /^\d+$/.test(segs[i + 1] || "")) {
        prefixSegs.push("u", segs[i + 1]);
        i += 2;
      } else if (segs[i + 1] === "global" && !/^(?:project|projects|about|shared|flow|tools|fx|u)$/.test(segs[i])) {
        prefixSegs.push(segs[i], "global");
        i += 2;
      } else {
        break;
      }
    }
    return prefixSegs.length > 0 ? `/${prefixSegs.join("/")}` : "";
  }
  function routerQueryParamsKey(router) {
    const cached = routerQueryParamKeys.get(router);
    if (cached) return cached;
    const candidateKeys = Array.from(/* @__PURE__ */ new Set([...Object.keys(router), "urlSerializer"]));
    for (const key of candidateKeys) {
      const serializer = readOwn(router, key);
      if (!serializer || typeof serializer !== "object" || serializer === window || serializer === document || serializer instanceof Node) {
        continue;
      }
      const parse = readOwn(serializer, "parse");
      if (typeof parse !== "function") continue;
      try {
        const tree = parse.call(
          serializer,
          "/?__flow_qp=1"
        );
        if (!tree || typeof tree !== "object") continue;
        const treeKeys = Array.from(/* @__PURE__ */ new Set([...Object.keys(tree), "queryParams"]));
        for (const treeKey of treeKeys) {
          const qp = readOwn(tree, treeKey);
          if (qp && typeof qp === "object" && !Array.isArray(qp) && readOwn(qp, "__flow_qp") === "1") {
            routerQueryParamKeys.set(router, treeKey);
            return treeKey;
          }
        }
      } catch {
      }
    }
    return "queryParams";
  }
  function navigateSpa(router, commands) {
    const qpKey = routerQueryParamsKey(router);
    return router.navigate(commands, { [qpKey]: flowQueryParams() });
  }
  function buildProjectUrl(projectId, subroute = "") {
    const prefix = activeProjectPrefix();
    const cleanSub = Array.isArray(subroute) ? subroute.filter(Boolean).map((seg) => encodeURIComponent(String(seg))).join("/") : String(subroute).replace(/^\/+/, "");
    const suffix = cleanSub ? `/${cleanSub}` : "";
    const url = new URL(
      `${prefix}/project/${encodeURIComponent(projectId)}${suffix}`,
      location.origin
    );
    for (const [k, v] of Object.entries(flowQueryParams())) {
      url.searchParams.set(k, v);
    }
    return url.href;
  }
  function findRouter() {
    const isRouter = (cand) => Boolean(
      cand && typeof cand === "object" && cand !== window && cand !== document && cand !== window.navigation && !(cand instanceof Node) && !Array.isArray(cand) && !(cand instanceof Map) && typeof cand.navigate === "function" && "location" in cand && "options" in cand
    );
    const ownMaps = (obj) => {
      const maps = [];
      const named = readOwn(obj, "records");
      if (named instanceof Map) maps.push(named);
      for (const key of Object.keys(obj)) {
        const val = readOwn(obj, key);
        if (val instanceof Map && !maps.includes(val)) {
          maps.push(val);
        }
      }
      return maps;
    };
    const seenLViews = /* @__PURE__ */ new Set();
    const seenObjs = /* @__PURE__ */ new Set();
    const seenInjectors = /* @__PURE__ */ new Set();
    const inspectInjector = (injRoot) => {
      let inj = injRoot;
      for (let d = 0; d < 6 && inj && typeof inj === "object"; d += 1) {
        if (seenInjectors.has(inj)) break;
        seenInjectors.add(inj);
        for (const records of ownMaps(inj)) {
          for (const rec of records.values()) {
            if (isRouter(rec)) return rec;
            const recVal = readOwn(rec, "value");
            if (isRouter(recVal)) return recVal;
          }
        }
        const parent = readOwn(inj, "parent");
        inj = parent && typeof parent === "object" ? parent : null;
      }
      return null;
    };
    const inspectLViewTree = (startLv) => {
      if (!Array.isArray(startLv)) return null;
      const queue = [[startLv, 0]];
      while (queue.length > 0) {
        const next = queue.shift();
        if (!next) break;
        const [lv, depth] = next;
        if (!Array.isArray(lv) || seenLViews.has(lv)) continue;
        seenLViews.add(lv);
        for (const slot of lv) {
          if (!slot || typeof slot !== "object" || slot instanceof Node) {
            continue;
          }
          if (isRouter(slot)) return slot;
          if ("parent" in slot || ownMaps(slot).length > 0) {
            const fromInj = inspectInjector(slot);
            if (fromInj) return fromInj;
          }
          if (seenObjs.has(slot)) continue;
          seenObjs.add(slot);
          if (!Array.isArray(slot) && !(slot instanceof Map)) {
            const keys = Object.keys(slot);
            for (let i = 0; i < keys.length && i < 30; i += 1) {
              const val = readOwn(slot, keys[i]);
              if (isRouter(val)) return val;
              if (val && typeof val === "object" && !(val instanceof Node) && !Array.isArray(val) && !(val instanceof Map) && ("parent" in val || ownMaps(val).length > 0)) {
                const fromNested = inspectInjector(val);
                if (fromNested) return fromNested;
              }
            }
          }
        }
        if (depth < 8) {
          if (Array.isArray(lv[3])) queue.push([lv[3], depth + 1]);
          if (Array.isArray(lv[15])) queue.push([lv[15], depth + 1]);
        }
      }
      return null;
    };
    const els = document.querySelectorAll(
      "flow-project-shell, flow-project-page, flow-character-edit-page, flow-editor-dispatcher, flow-editor-page, flow-scene-builder, router-outlet, aisandbox-root, app-root, main"
    );
    for (const el of els) {
      const hit = inspectLViewTree(resolveLView(el));
      if (hit) return hit;
    }
    if (runtimeState.ngLViewMap instanceof Map) {
      for (const lv of runtimeState.ngLViewMap.values()) {
        const hit = inspectLViewTree(lv);
        if (hit) return hit;
      }
    }
    return null;
  }
  var SCENE_CREATE_TIMEOUT_MS = 3e4;
  function readSceneId(scene) {
    if (typeof scene === "string" && scene) return scene;
    const id = readOwn(scene, "id");
    return typeof id === "string" && id ? id : void 0;
  }
  function sceneIds(tiles) {
    return [...tiles?.entries() ?? []].flatMap(([id, tile]) => tile.type === "SCENE" && !tile.isPending ? [String(tile.id ?? id)] : []);
  }
  async function createScene(helper, getMap, workflowIds) {
    const before = new Set(sceneIds(getMap()));
    const resultField = frontendBuild(readBuildLabel())?.projectStore.mutations?.sceneCreated ?? "VWa";
    let confirmedId;
    let failure2;
    const completion = {
      resolve: (scene) => {
        confirmedId ??= readSceneId(scene);
      },
      reject: (error) => {
        failure2 ??= error instanceof Error ? error.message : String(error ?? "create_scene_failed");
      }
    };
    const deadline = performance.now() + SCENE_CREATE_TIMEOUT_MS;
    void Promise.resolve().then(() => helper.mutate({
      type: "create_scene",
      rg: workflowIds,
      Fc: void 0,
      wc: void 0,
      aspectRatio: 1,
      De: completion,
      ve: completion
    })).then((response) => {
      completion.resolve(readOwn(response, resultField));
    }, completion.reject);
    while (performance.now() < deadline) {
      if (confirmedId) return { ok: true, id: confirmedId };
      if (failure2) return { ok: false, error: failure2 };
      const added = sceneIds(getMap()).filter((id) => !before.has(id));
      if (added.length === 1) return { ok: true, id: added[0] };
      await delay(200);
    }
    return { ok: false, error: "scene_creation_outcome_unknown" };
  }
  function pickerAssetMatches(a, target) {
    if (!a || typeof a !== "object") return false;
    const aids = [
      readOwn(a, "id"),
      readOwn(a, "workflowId"),
      readOwn(a, "entityId"),
      readOwn(a, "mediaId"),
      readOwn(a, "primaryMediaId")
    ].filter(Boolean).map(String);
    if (aids.includes(target.id)) return true;
    if (target.primaryMediaId && aids.includes(String(target.primaryMediaId))) {
      return true;
    }
    const rawUrl = readMediaUrl(a) || readMediaUrl(readOwn(a, "Kb")) || readMediaUrl(readOwn(a, "Fb")) || characterLookMedia(a).url;
    const targetFife = target.fife ? fifeBase(normalizeFlowMediaUrl(target.fife)) : "";
    const aFife = rawUrl ? fifeBase(normalizeFlowMediaUrl(rawUrl)) : "";
    return Boolean(targetFife && aFife && targetFife === aFife);
  }
  function pickerElementMatches(el, target, mediaSelector = "img[src], video[src]") {
    if (!el || el.getClientRects().length === 0) return false;
    const lv = resolveLView(el);
    if (Array.isArray(lv)) {
      for (const cand of lv) {
        if (!cand || typeof cand !== "object" || cand instanceof Node) continue;
        if (pickerAssetMatches(cand, target)) return true;
        const assetField = readOwn(cand, "asset");
        const inner = typeof assetField === "function" ? assetField.call(cand) : assetField;
        if (pickerAssetMatches(inner, target)) return true;
      }
    }
    if (target.lowName) {
      const titleEl = el.querySelector(".asset-title");
      const txt = ((titleEl ? elText(titleEl) : "") || elText(el) || el.getAttribute("aria-label") || "").toLowerCase();
      if (txt && txt.includes(target.lowName)) return true;
    }
    if (target.url || target.fife) {
      const targetFife = target.fife ? fifeBase(normalizeFlowMediaUrl(target.fife)) : "";
      for (const m of el.querySelectorAll(mediaSelector)) {
        const s = m.getAttribute("src") || "";
        if (!s) continue;
        if (target.url && (s === target.url || target.url.includes(s)) || targetFife && fifeBase(normalizeFlowMediaUrl(s)) === targetFife) {
          return true;
        }
      }
    }
    return false;
  }
  function readTooltipSlotValue(cand, key) {
    const val = readOwn(cand, key);
    if (typeof val === "string") return val.trim();
    if (typeof val === "function" && val.length === 0) {
      try {
        const out = val.call(cand);
        if (typeof out === "string") return out.trim();
      } catch {
        return "";
      }
    }
    return "";
  }
  function scanLViewTooltip(lv, hostNode, seen = /* @__PURE__ */ new Set()) {
    seen.add(lv);
    for (const slot of lv) {
      if (Array.isArray(slot) && slot[0] === hostNode && !seen.has(slot)) {
        const nested = scanLViewTooltip(slot, hostNode, seen);
        if (nested) return nested;
      }
    }
    for (const key of ["message", "Sf", "CA"]) {
      for (const cand of lv) {
        if (!cand || typeof cand !== "object" || cand instanceof Node || cand instanceof Error || Array.isArray(cand) || cand instanceof Map) {
          continue;
        }
        const text = readTooltipSlotValue(cand, key);
        if (text) return text;
      }
    }
    return "";
  }
  function readAngularTooltip(el) {
    if (!el) return "";
    const hostItem = el.closest("flow-menu-item, .extend-clip-option") || el;
    const seenLViews = /* @__PURE__ */ new Set();
    const innerNodes = Array.from(hostItem.querySelectorAll("*"));
    const targets = [...innerNodes, el, hostItem];
    for (const node of targets) {
      let lv = resolveLView(node);
      for (let d = 0; d < 3 && Array.isArray(lv); d += 1) {
        if (d > 0 && lv[0] instanceof Node && lv[0] !== hostItem && !hostItem.contains(lv[0])) {
          break;
        }
        if (!seenLViews.has(lv)) {
          seenLViews.add(lv);
          const found = scanLViewTooltip(lv, hostItem);
          if (found) return found;
        }
        lv = Array.isArray(lv[3]) ? lv[3] : Array.isArray(lv[15]) ? lv[15] : null;
      }
    }
    for (const node of [el, hostItem, ...innerNodes]) {
      const attr = (node.getAttribute("mattooltip") || node.getAttribute("title") || "").trim();
      if (attr) return attr;
    }
    return "";
  }

  // ts/agent_settings_wire.ts
  var MESSAGE_METHODS = /* @__PURE__ */ new Set(["PH", "QH", "rR", "sR", "clone"]);
  function metadataSettings(response, wire) {
    const read = readOwn(response, wire?.metadata ?? "vn");
    if (typeof read !== "function") throw new Error("Project settings are unavailable");
    return read.call(response);
  }
  function agentSettingsWire(flow, wire) {
    if (!wire) return { flow, settings: (value) => value };
    const format = wire;
    const originals = /* @__PURE__ */ new WeakMap();
    const raw = (data) => originals.get(data) ?? data;
    function view(data) {
      const proxy = new Proxy(data, {
        has: (target, key) => Reflect.has(target, typeof key === "string" ? format.methods[key] ?? key : key),
        get(target, key) {
          if (typeof key !== "string" || key === "constructor") return Reflect.get(target, key);
          const method2 = Reflect.get(target, format.methods[key] ?? key);
          if (typeof method2 !== "function") return method2;
          return (...args) => {
            const result = method2.apply(target, args);
            if (key === "ML") return result.map(view);
            return MESSAGE_METHODS.has(key) ? view(result) : result;
          };
        }
      });
      originals.set(proxy, data);
      return proxy;
    }
    function catalogue(value) {
      const groups = readOwn(value, format.groups);
      const image = readOwn(groups, format.imageModels);
      const video = readOwn(groups, format.videoModels);
      const tiers = readOwn(value, format.tierDefaults);
      if (!Array.isArray(image) || !Array.isArray(video) || typeof tiers !== "object" || !tiers) return;
      return { og: { XH: image, vo: video }, Wx: tiers };
    }
    const bindings = {
      ...flow,
      settings: new Proxy(flow.settings, { construct: (type) => view(new type()) }),
      card: new Proxy(flow.card, { construct: (type) => view(new type()) }),
      finish: (data) => {
        const finished = flow.finish(raw(data));
        return originals.has(data) ? view(finished) : finished;
      },
      message: (data, type, field2, value) => flow.message(raw(data), type, field2, raw(value)),
      string: (data, field2, value) => flow.string(raw(data), field2, value),
      strings: (data, field2, values) => flow.strings(raw(data), field2, values),
      enumValue: (data, field2, value) => flow.enumValue(raw(data), field2, value),
      integer: (data, field2, value) => flow.integer(raw(data), field2, value),
      boolean: (data, field2, value) => flow.boolean(raw(data), field2, value),
      setCards: (memory, cards) => flow.setCards(raw(memory), cards.map(raw)),
      setMemoryEnabled: (memory, enabled) => flow.setMemoryEnabled(raw(memory), enabled),
      fetchModels: async (service2) => {
        const models = catalogue(await flow.fetchModels(service2));
        if (!models) throw new Error("Flow model catalogue is unavailable");
        return models;
      },
      modelOptions: ({ Mw, serviceTier, filters, locale }) => flow.modelOptions({
        [wire.families]: Mw,
        serviceTier,
        filters: { [wire.usages]: filters.Jl, aspectRatio: filters.aspectRatio },
        locale
      }).map((option) => ({
        ...option,
        Zf: Reflect.get(option, wire.modelId)
      })),
      defaultModel: ({ Wx, serviceTier, type }) => flow.defaultModel({
        [wire.tierDefaults]: Wx,
        serviceTier,
        type
      }),
      selectModel: ({ Nba, options: options2 }) => flow.selectModel({
        [wire.preferredModel]: Nba,
        options: options2
      })
    };
    return { flow: bindings, settings: (value) => view(value), catalogue };
  }
  function settingsRequest(flow, message, wire) {
    const descriptor = new flow.rpc(flow.updateMethod);
    const encode = readOwn(descriptor, wire?.encode ?? "Db");
    if (typeof encode !== "function") throw new Error("Project settings request is unavailable");
    return encode.call(descriptor, message);
  }
  function resolveSettingsExports(format, namespace2) {
    const exports = Object.fromEntries(
      Object.entries(format.exports).map(([key, name]) => [key, readOwn(namespace2, name)])
    );
    const local = format.local;
    if (local) {
      const descriptor = { ...local.updateMethod.values };
      for (const [field2, name] of Object.entries(local.updateMethod.exports)) {
        descriptor[field2] = readOwn(namespace2, name);
      }
      const marker = readOwn(namespace2, local.updateMethod.marker);
      if (typeof marker === "symbol") descriptor[marker] = true;
      const models = readOwn(namespace2, format.exports.modelService);
      const prototype = typeof models === "function" ? models.prototype : void 0;
      const load = readOwn(prototype, local.fetchModels);
      exports.modelKey = [...local.modelKey];
      exports.updateMethod = typeof marker === "symbol" ? descriptor : void 0;
      exports.fetchModels = typeof load === "function" ? (service2) => load.call(service2) : void 0;
    }
    return exports;
  }

  // ts/open_upload_trigger.ts
  function uploadUiAction(action) {
    if (action === "accept_consent") {
      const dialog = document.querySelector("flow-upload-consent-dialog");
      if (!dialog) return false;
      const btn = Array.from(
        dialog.querySelectorAll('button, [role="button"]')
      ).find((el) => {
        if (!isVisibleEnabled(el)) return false;
        const txt = elText(el);
        return /^(?:i agree,\s*do not show again|i agree)$/i.test(txt);
      });
      if (btn) {
        btn.click();
        return true;
      }
      return false;
    }
    const promptBox = document.querySelector("flow-prompt-box");
    const els = [
      ...Array.from(
        promptBox?.querySelectorAll('button, [role="button"]') ?? []
      ),
      ...Array.from(document.querySelectorAll('button, [role="button"]'))
    ];
    const trigger = els.find((el) => {
      if (!isVisibleEnabled(el)) return false;
      const label = (el.getAttribute("aria-label") || elText(el) || el.getAttribute("title") || "").trim();
      return /^(?:start|end)$|add ingredients to the prompt box|add frame|first frame|upload|attach|reference|add_photo_alternate|add_a_photo/i.test(
        label
      );
    });
    if (trigger) {
      trigger.click();
      return true;
    }
    return false;
  }

  // ts/project_store.ts
  var session = null;
  var boundStore = null;
  var boundHandle = null;
  var mutationChain = Promise.resolve();
  var mutationGates = /* @__PURE__ */ new WeakMap();
  function projectInRoute() {
    return /\/project\/([^/?#]+)/.exec(location.pathname)?.[1] ?? null;
  }
  function isCurrent({ projectId, service: service2, format }) {
    const currentProject = readOwn(service2, format.projectId);
    const lifecycle = readOwn(service2, format.lifecycle);
    return projectInRoute() === projectId && (!format.lifecycle || Boolean(lifecycle) && !readOwn(lifecycle, format.destroyed)) && typeof currentProject === "function" && currentProject.call(service2) === projectId;
  }
  function clearProjectStore() {
    boundStore = null;
    boundHandle = null;
    clearStore();
  }
  function activeBoundStore() {
    if (!boundStore || runtimeState.store !== boundHandle || !isCurrent(boundStore)) {
      if (boundHandle && runtimeState.store === boundHandle) {
        clearProjectStore();
      } else {
        boundStore = null;
        boundHandle = null;
      }
      return null;
    }
    return boundStore;
  }
  function currentProjectStore(projectId) {
    const active = activeBoundStore();
    return active?.projectId === projectId ? active : null;
  }
  function projectQuery({ projectId, service: service2, format }) {
    const tiles = readOwn(service2, format.tilesService);
    const queryKey = readOwn(tiles, "queryKey");
    const cache = readOwn(readOwn(tiles, format.queryClient), "queryCache");
    const find = readOwn(cache, "find");
    if (typeof queryKey !== "function" || typeof find !== "function") return void 0;
    const key = queryKey.call(tiles, projectId);
    if (!isProjectKey(key, projectId)) return void 0;
    const query = find.call(cache, { queryKey: key, exact: true });
    return isProjectKey(query?.queryKey, projectId) ? query : void 0;
  }
  function isProjectKey(key, projectId) {
    return Array.isArray(key) && key.length === 2 && key[0] === "PROJECT_TILES" && key[1] === projectId;
  }
  function isProjectStorePending(store) {
    if (!isCurrent(store)) return false;
    const signalQuery = readOwn(store.service, store.format.tileQuery);
    if (signalQuery && typeof signalQuery === "object" && "isPending" in signalQuery) {
      const isPending = readOwn(signalQuery, "isPending");
      if (typeof isPending === "function" ? Boolean(isPending.call(signalQuery)) : isPending === true) {
        return true;
      }
    }
    return projectQuery(store)?.state.status === "pending";
  }
  function indexTileRows(rows) {
    if (!Array.isArray(rows)) return null;
    const tiles = /* @__PURE__ */ new Map();
    for (const tile of rows) {
      if (typeof tile?.id !== "string" || !tile.id || typeof tile.type !== "string" || tiles.has(tile.id)) {
        return null;
      }
      tiles.set(tile.id, tile);
    }
    return tiles;
  }
  function tileMap(data, field2) {
    const direct = indexTileRows(readOwn(data, field2));
    if (direct && direct.size) return direct;
    if (data && typeof data === "object") {
      for (const v of Object.values(data)) {
        if (Array.isArray(v) && v.length && typeof v[0]?.id === "string" && typeof v[0]?.type === "string") {
          const m = indexTileRows(v);
          if (m) return m;
        }
      }
    }
    return direct;
  }
  function readProjectStore(store) {
    if (!isCurrent(store) || isProjectStorePending(store)) return null;
    const query = projectQuery(store);
    if (query) {
      const cached = tileMap(query.state.data, store.format.rows);
      if (cached) return cached;
    }
    const signalQuery = readOwn(store.service, store.format.tileQuery);
    if (!signalQuery || typeof signalQuery !== "object" || !("data" in signalQuery)) return null;
    const readData = readOwn(signalQuery, "data");
    const signalData = typeof readData === "function" ? readData.call(signalQuery) : readData;
    return indexTileRows(signalData) ?? tileMap(signalData, store.format.rows);
  }
  function projectStore(projectId, expectedSession) {
    const active = currentProjectStore(projectId);
    return active && session === expectedSession ? active : null;
  }
  function isAngularSignal(fn) {
    return Object.getOwnPropertySymbols(fn).length > 0;
  }
  function resolveAsyncMutator(owner, mutator) {
    if (typeof mutator === "function" && !isAngularSignal(mutator)) {
      return (payload) => Promise.resolve(mutator.call(owner, payload));
    }
    if (!mutator || typeof mutator !== "object") return null;
    const keys = Reflect.ownKeys(mutator);
    for (const key of ["mutateAsync", "oe", "re", "Ie"]) {
      if (!keys.includes(key)) continue;
      const fn = readOwn(mutator, key);
      if (typeof fn === "function" && !isAngularSignal(fn)) {
        return (payload) => Promise.resolve(fn.call(mutator, payload));
      }
    }
    if (keys.includes("mutate") && keys.includes("reset")) {
      for (const key of keys) {
        if (typeof key !== "string" || key === "mutate" || key === "reset") continue;
        const fn = readOwn(mutator, key);
        if (typeof fn === "function" && !isAngularSignal(fn) && fn.length >= 1) {
          return (payload) => Promise.resolve(fn.call(mutator, payload));
        }
      }
    }
    return null;
  }
  async function dispatchThroughQueue(store, queue, payload) {
    const mutate = readOwn(queue, "mutate");
    if (typeof mutate !== "function") throw new Error("store_mutate_missing");
    const readItems = readOwn(queue, "ka");
    if (typeof readItems !== "function") {
      return await Promise.resolve(mutate.call(queue, payload));
    }
    let streamError = null;
    const stream = readOwn(queue, store.format.errorStream);
    const subscribe = readOwn(stream, "subscribe");
    const sub = typeof subscribe === "function" ? subscribe.call(stream, (event) => {
      const eventMutation = readOwn(event, "mutation");
      const error = readOwn(event, "error");
      if (error && (!eventMutation || eventMutation === payload)) {
        streamError = error;
      }
    }) : void 0;
    try {
      mutate.call(queue, payload);
      for (let i = 0; i < 400; i += 1) {
        if (streamError) {
          throw streamError instanceof Error ? streamError : new Error(String(streamError));
        }
        const snapshot = readItems.call(queue);
        const items = readOwn(snapshot, "items");
        const queued = Array.isArray(items) && items.some((entry) => readOwn(entry, "mutation") === payload);
        if (!queued) {
          const readError = readOwn(queue, "error");
          const queueErr = typeof readError === "function" ? readError.call(queue) : void 0;
          if (queueErr) {
            throw queueErr instanceof Error ? queueErr : new Error(String(queueErr));
          }
          return void 0;
        }
        await delay(25);
      }
      throw new Error("mutation_timeout");
    } finally {
      sub?.unsubscribe?.();
    }
  }
  async function dispatchStoreMutation(store, rawPayload) {
    if (!activeProjectStoreFormat()) {
      clearProjectStore();
      throw new Error("unsupported_front_end");
    }
    if (activeBoundStore() !== store || !isCurrent(store)) {
      clearProjectStore();
      throw new Error("project_store_changed");
    }
    const payload = withMutationAliases(rawPayload);
    const mutator = resolveAsyncMutator(store.service, readOwn(store.service, store.format.mutator));
    if (mutator) {
      return await mutator(payload);
    }
    const dispatch = storeDispatcher(store);
    if (typeof dispatch === "function") {
      const tilesService = readOwn(store.service, store.format.tilesService);
      const result = await dispatch.call(tilesService, store.projectId, payload);
      await refreshProjectStore(store).catch(() => null);
      return result;
    }
    const queue = readOwn(store.service, "ha");
    if (queue && typeof queue === "object") {
      return await dispatchThroughQueue(store, queue, payload);
    }
    throw new Error("store_mutate_missing");
  }
  function mutateStore(store, payload) {
    const gate = mutationGates.get(payload);
    mutationGates.delete(payload);
    const prev = mutationChain;
    const run = prev.then(() => dispatchStoreMutation(store, payload));
    const settled = run.then(() => void 0, () => void 0);
    mutationChain = gate ? prev.then(() => Promise.race([settled, gate])) : settled;
    return run;
  }
  function installProjectStore(store, views) {
    const handle = {
      projectId: store.projectId,
      isCurrent: () => isCurrent(store),
      getTileMap: () => readProjectStore(store),
      isReady: () => isCurrent(store) && !isProjectStorePending(store),
      mutate: (payload) => mutateStore(store, payload),
      rename: (id, displayName) => mutateStore(store, {
        type: "single_tile",
        Xc: id,
        Uc: id,
        Ve: { type: "set_display_name", displayName }
      })
    };
    boundStore = store;
    boundHandle = handle;
    if (views) runtimeState.ngLViewMap = views;
    runtimeState.projectId = store.projectId;
    runtimeState.routePath = location.pathname;
    runtimeState.store = handle;
  }
  function verifiedStoreLayout() {
    const format = activeProjectStoreFormat();
    if (!format) return null;
    const frontEnd = readOwn(window, "default_AiSandboxAngularFrontend");
    const storeClass = readOwn(frontEnd, format.storeClass);
    return typeof storeClass === "function" ? { format, storeClass } : null;
  }
  function findProjectStoreInView(view, projectId, seen = /* @__PURE__ */ new Set()) {
    if (!Array.isArray(view)) return [];
    const layout = verifiedStoreLayout();
    if (!layout) return [];
    const { format, storeClass } = layout;
    const matches = [];
    const consider = (value) => {
      if (!value || typeof value !== "object" || seen.has(value)) return;
      seen.add(value);
      if (!(value instanceof storeClass)) return;
      const candidate = { projectId, service: value, format };
      if (isCurrent(candidate)) matches.push(candidate);
    };
    for (const slot of view) {
      consider(slot);
      if (!slot || typeof slot !== "object" || slot instanceof Node) continue;
      const keys = new Set(format.componentSlots);
      try { for (const k of Object.keys(slot)) keys.add(k); } catch {}
      for (const key of keys) {
        let v;
        try { v = Object.getOwnPropertyDescriptor(slot, key)?.value; } catch {}
        consider(v);
      }
    }
    return matches;
  }
  function projectStoreStatus(projectId) {
    const build = readBuildLabel();
    if (!activeProjectStoreFormat()) {
      clearProjectStore();
      return { ok: false, error: "unsupported_front_end", build };
    }
    if (projectInRoute() !== projectId) return { ok: false, error: "project_changed" };
    const store = currentProjectStore(projectId);
    if (!store) return { ok: false, error: "collection_store_not_bound" };
    if (isProjectStorePending(store)) {
      return { ok: false, bound: true, error: "store_loading" };
    }
    if (!readProjectStore(store)) {
      return { ok: false, error: "collection_store_not_bound" };
    }
    session ??= crypto.randomUUID();
    return { ok: true, bound: true, session };
  }
  function selectProjectStoreCandidate(candidates) {
    if (candidates.length === 1) return candidates[0];
    const ready = candidates.filter((store) => Boolean(readProjectStore(store)));
    return ready.length === 1 ? ready[0] : void 0;
  }
  // solas: o Flow troca os nomes minificados a cada build. Quando o formato conhecido não acha o
  // store, deriva um novo pela FORMA dos objetos: signal que devolve o projectId, serviço de tiles
  // com queryKey(["PROJECT_TILES", id]) e queryClient, query de tiles, dispatcher de mutações.
  function solasAutoDerive(maps, projectId) {
    const label = readBuildLabel();
    let fe;
    try { fe = window.default_AiSandboxAngularFrontend; } catch {}
    if (!label || !fe || !projectId) return false;
    const own = (o, k) => { try { return Object.getOwnPropertyDescriptor(o, k)?.value; } catch { return void 0; } };
    const isSig = (f) => typeof f === "function" && Object.getOwnPropertySymbols(f).length > 0;
    const call0 = (f) => { try { return f(); } catch { return void 0; } };
    const looksTiles = (a) => Array.isArray(a) && (a.length === 0 || typeof a[0]?.id === "string" && typeof a[0]?.type === "string");
    let feKeys;
    const feKeyOf = (ctor) => {
      feKeys ??= Object.keys(fe);
      for (const k of feKeys) if (own(fe, k) === ctor) return k;
      return null;
    };
    const infos = new Map();
    const seen = new Set();
    const analyze = (x) => {
      let pidKey = null, tilesKey = null, qcKey = null;
      for (const k of Object.keys(x)) {
        const v = own(x, k);
        if (!pidKey && isSig(v) && call0(v) === projectId) { pidKey = k; continue; }
        if (!tilesKey && v && typeof v === "object") {
          const qk = readOwn(v, "queryKey");
          if (typeof qk !== "function") continue;
          let key;
          try { key = qk.call(v, projectId); } catch {}
          if (!isProjectKey(key, projectId)) continue;
          for (const k2 of Object.keys(v)) if (readOwn(own(v, k2), "queryCache")) { qcKey = k2; break; }
          if (qcKey) tilesKey = k;
        }
      }
      if (!pidKey || !tilesKey) return null;
      const storeClass = feKeyOf(x.constructor);
      if (!storeClass) return null;
      let tileQuery = null, mutations = 0;
      for (const k of Object.keys(x)) {
        const v = own(x, k);
        if (!v || typeof v !== "object") continue;
        if ("mutate" in v && "reset" in v) mutations++;
        if (!tileQuery && "isPending" in v && "data" in v) {
          const d = readOwn(v, "data");
          if (looksTiles(typeof d === "function" ? call0(() => d.call(v)) : d)) tileQuery = k;
        }
      }
      const tiles = own(x, tilesKey);
      let dispatcher = null;
      for (let p = tiles; p && p !== Object.prototype && !dispatcher; p = Object.getPrototypeOf(p)) {
        for (const n of Object.getOwnPropertyNames(p)) {
          let f;
          try { f = Object.getOwnPropertyDescriptor(p, n)?.value; } catch {}
          if (typeof f === "function" && f.length === 2 && /["']create_collection["']/.test(Function.prototype.toString.call(f))) { dispatcher = n; break; }
        }
      }
      let rows = null;
      try {
        const cache = readOwn(own(tiles, qcKey), "queryCache");
        const q = readOwn(cache, "find").call(cache, { queryKey: tiles.queryKey(projectId), exact: true });
        const data = q?.state?.data;
        if (data && typeof data === "object") {
          const arrs = Object.keys(data).filter((k) => looksTiles(data[k]));
          rows = arrs.find((k) => data[k].length) ?? arrs[0] ?? null;
        }
      } catch {}
      const score = (tileQuery ? 4 : 0) + (dispatcher ? 3 : 0) + (rows ? 1 : 0) + mutations;
      return { ctor: x.constructor, storeClass, pidKey, tilesKey, qcKey, tileQuery, dispatcher, rows, score, slots: new Set() };
    };
    const consider = (x, slotKey) => {
      if (!x || typeof x !== "object" || Array.isArray(x) || x instanceof Node || seen.has(x)) return;
      seen.add(x);
      let info = infos.get(x.constructor);
      if (!info) {
        info = analyze(x);
        if (!info) return;
        infos.set(x.constructor, info);
      }
      if (slotKey) info.slots.add(slotKey);
    };
    for (const map of maps) {
      if (!isNgLViewMap(map)) continue;
      let views;
      try { views = [...Map.prototype.values.call(map)]; } catch { continue; }
      for (const view of views) {
        if (!Array.isArray(view)) continue;
        for (const slot of view) {
          if (!slot || typeof slot !== "object" || slot instanceof Node) continue;
          consider(slot, null);
          let ks = [];
          try { ks = Object.keys(slot); } catch {}
          for (const k of ks) consider(own(slot, k), k);
        }
      }
    }
    const best = [...infos.values()].sort((a, b) => b.score - a.score)[0];
    if (!best || !best.tileQuery && !best.dispatcher) return false;
    const base = VERIFIED_BUILDS.get([...VERIFIED_BUILDS.keys()].sort().pop());
    const projectStore = {
      ...base.projectStore,
      storeClass: best.storeClass,
      projectId: best.pidKey,
      tilesService: best.tilesKey,
      queryClient: best.qcKey,
      tileQuery: best.tileQuery ?? base.projectStore.tileQuery,
      dispatcher: best.dispatcher ?? base.projectStore.dispatcher,
      rows: best.rows ?? base.projectStore.rows,
      mutator: "__solas_none__",
      lifecycle: null,
      destroyed: null,
      componentSlots: [...new Set([...best.slots, ...base.projectStore.componentSlots])],
      solasAuto: true
    };
    solasAutoFormat.set(label, { ...base, projectStore });
    solasBuildAlias.delete(label);
    return true;
  }
  function bindProjectStore(maps, projectId) {
    const first = bindProjectStoreOnce(maps, projectId);
    if (first.ok || first.error === "project_changed" || first.error === "store_loading") return first;
    if (!solasAutoDerive(maps, projectId)) return first;
    return bindProjectStoreOnce(maps, projectId);
  }
  function bindProjectStoreOnce(maps, projectId) {
    const build = readBuildLabel();
    if (!activeProjectStoreFormat()) {
      clearProjectStore();
      return { ok: false, error: "unsupported_front_end", build };
    }
    if (projectInRoute() !== projectId) return { ok: false, error: "project_changed" };
    if (!verifiedStoreLayout()) {
      clearProjectStore();
      return { ok: false, error: "collection_store_not_bound" };
    }
    const seen = /* @__PURE__ */ new Set();
    const candidates = [];
    for (const map of maps) {
      if (!isNgLViewMap(map)) continue;
      for (const view of map.values()) {
        for (const store of findProjectStoreInView(view, projectId, seen)) {
          candidates.push({ store, views: map });
        }
      }
    }
    const selectedStore = selectProjectStoreCandidate(candidates.map(({ store }) => store));
    const selected = candidates.find(({ store }) => store === selectedStore);
    if (!selected) {
      clearProjectStore();
      return candidates.length > 1 ? { ok: false, error: "ambiguous_collection_store" } : { ok: false, error: "collection_store_not_bound" };
    }
    installProjectStore(selected.store, selected.views);
    return projectStoreStatus(projectId);
  }
  function projectWriteChecks(scope) {
    const store = activeBoundStore();
    const query = store && projectQuery(store);
    const ready = Boolean(store && query && query.state.status !== "pending" && tileMap(query.state.data, store.format.rows));
    const dispatcher = Boolean(store && typeof storeDispatcher(store) === "function");
    const refetch = typeof query?.fetch === "function";
    return [
      { name: `${scope}_store`, ok: ready, detail: ready ? "ready" : "not ready for the active project" },
      { name: `${scope}_dispatcher`, ok: dispatcher, detail: dispatcher ? "present" : "missing" },
      { name: `${scope}_refetch`, ok: refetch, detail: refetch ? "present" : "missing" }
    ];
  }
  function storeDispatcher({ service: service2, format }) {
    return readOwn(readOwn(service2, format.tilesService), format.dispatcher);
  }
  async function submitProjectMutation(store, payload) {
    const dispatch = storeDispatcher(store);
    if (!isCurrent(store) || activeBoundStore() !== store || typeof dispatch !== "function") {
      throw new Error("project_store_changed");
    }
    await dispatch.call(readOwn(store.service, store.format.tilesService), store.projectId, payload);
  }
  async function refreshProjectStore(store) {
    if (!isCurrent(store) || activeBoundStore() !== store) return null;
    const query = projectQuery(store);
    if (typeof query?.fetch !== "function") return null;
    const data = await query.fetch(void 0, { cancelRefetch: true });
    return isCurrent(store) && activeBoundStore() === store && projectQuery(store) === query ? tileMap(data, store.format.rows) : null;
  }
  var MUTATION_TIMEOUT_MS = 1e4;
  var MUTATION_CHECK_INTERVAL_MS = 250;
  var activeProjectMutations = /* @__PURE__ */ new Set();
  var projectMutationPending = false;
  var projectsToRefresh = /* @__PURE__ */ new Set();
  function beginProjectMutation() {
    const token = /* @__PURE__ */ Symbol("project_mutation");
    activeProjectMutations.add(token);
    projectMutationPending = true;
    let releaseGate;
    const gate = new Promise((resolve) => {
      releaseGate = resolve;
    });
    return {
      finish: () => {
        if (!activeProjectMutations.delete(token)) return;
        projectMutationPending = activeProjectMutations.size > 0;
        releaseGate?.();
      },
      attach: (payload) => {
        mutationGates.set(payload, gate);
        return payload;
      }
    };
  }
  async function mutateAndVerify(store, payload, verified) {
    const mutation = beginProjectMutation();
    projectsToRefresh.add(store.projectId);
    let timer;
    let timedOut = false;
    const timeout = new Promise((resolve) => {
      timer = setTimeout(() => {
        timedOut = true;
        resolve(null);
      }, MUTATION_TIMEOUT_MS);
    });
    const work = (async () => {
      try {
        await submitProjectMutation(store, payload).catch(() => {
        });
        while (!timedOut && activeBoundStore() === store && isCurrent(store)) {
          const tiles = await refreshProjectStore(store).catch(() => null);
          if (timedOut) return null;
          if (tiles && verified(tiles)) {
            projectsToRefresh.delete(store.projectId);
            return tiles;
          }
          await Promise.race([delay(MUTATION_CHECK_INTERVAL_MS), timeout]);
        }
        return null;
      } catch {
        return null;
      } finally {
        mutation.finish();
      }
    })();
    try {
      return await Promise.race([work, timeout]);
    } finally {
      clearTimeout(timer);
    }
  }
  async function fetchProjectStore(store) {
    let timer;
    const timeout = new Promise((resolve) => {
      timer = setTimeout(() => resolve(null), MUTATION_TIMEOUT_MS);
    });
    try {
      return await Promise.race([refreshProjectStore(store), timeout]);
    } catch {
      return null;
    } finally {
      clearTimeout(timer);
    }
  }
  async function refreshAfterUnknown(store) {
    const tiles = await fetchProjectStore(store);
    if (tiles) projectsToRefresh.delete(store.projectId);
    return tiles;
  }

  // ts/project_upload.ts
  var MEDIA_UPLOAD_TIMEOUT_MS = 1e5;
  var MAX_VIDEO_SECONDS = 30;
  var TRANSCODE_POLL_INTERVAL_MS = 250;
  var TRANSCODE_REFETCH_STEPS = 6;
  var stagedInput;
  var libraryUploadPending = false;
  function stageMediaFiles() {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    stagedInput = input;
    return input;
  }
  function takeMediaFiles() {
    const files = Array.from(stagedInput?.files ?? []);
    stagedInput = void 0;
    return files;
  }
  async function waitForMedia(run, signal) {
    if (!signal) return run();
    signal.throwIfAborted();
    let abort;
    const deadline = new Promise((_, reject) => {
      abort = () => reject(signal.reason);
      signal.addEventListener("abort", abort, { once: true });
    });
    try {
      return await Promise.race([run(), deadline]);
    } finally {
      if (abort) signal.removeEventListener("abort", abort);
    }
  }
  function bindMediaUpload(page, format) {
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    const store = readOwn(page, format.store);
    const tiles = readOwn(store, format.tiles);
    const tileQuery = readOwn(store, format.tileQuery);
    const refetch = readOwn(tileQuery, "refetch");
    const dispatcher = readOwn(page, format.dispatcher);
    const submit = readOwn(dispatcher, "mutate");
    const injector = readOwn(page, format.injector);
    const get = readOwn(injector, "get");
    const consentType = readOwn(namespace2, format.consent);
    if (typeof tiles !== "function" || typeof submit !== "function" || typeof get !== "function" || typeof consentType !== "function") return;
    const exports = MEDIA_UPLOAD_EXPORTS.map((name) => [name, readOwn(namespace2, format.exports[name])]);
    if (exports.some(([, method2]) => typeof method2 !== "function")) return;
    try {
      const consent = get.call(injector, consentType);
      if (!consent || typeof consent !== "object") return;
      return {
        flow: Object.fromEntries(exports),
        consent,
        submit: (request) => submit.call(dispatcher, request),
        tiles: () => {
          const current = tiles.call(store);
          return Array.isArray(current) ? current : [];
        },
        refetchTiles: typeof refetch === "function" ? () => Promise.resolve(refetch.call(tileQuery)) : void 0,
        fields: format.fields
      };
    } catch {
      return void 0;
    }
  }
  function isTerminalMediaStatus(status) {
    return status === "success" || status === "failed" || status === "canceled";
  }
  function tileMediaPayload(tile) {
    const container = legacyTile(tile)?.Fb;
    const primaryId = cleanMediaId(tile.primaryMediaId);
    const history = readOwn(tile, "history");
    const fromHistory = primaryId && Array.isArray(history) ? history.find(
      (item) => Boolean(item && typeof item === "object" && cleanMediaId(readOwn(item, "id")) === primaryId)
    ) : void 0;
    const historyMedia = fromHistory ? legacyMedia(fromHistory) : void 0;
    const containerId = cleanMediaId(readOwn(container, "id"));
    if (primaryId && containerId && primaryId !== containerId) return historyMedia;
    if (container && historyMedia) {
      const containerStatus = container.Zc?.toLowerCase();
      const historyStatus = historyMedia.Zc?.toLowerCase();
      if (!isTerminalMediaStatus(containerStatus) && isTerminalMediaStatus(historyStatus)) {
        return historyMedia;
      }
      return container;
    }
    return container ?? historyMedia;
  }
  function transcodeFailureMessage(fileName, detail) {
    if (typeof detail === "string" && detail.trim()) {
      return `Flow failed to transcode ${fileName}: ${detail.trim()}`;
    }
    const message = readOwn(detail, "message");
    if (typeof message === "string" && message.trim()) {
      return `Flow failed to transcode ${fileName}: ${message.trim()}`;
    }
    return `Flow failed to transcode ${fileName}`;
  }
  function videoTranscodeState(tile, fileName) {
    const media = tileMediaPayload(tile);
    const status = media?.Zc?.toLowerCase();
    const uploadedFlag = readOwn(media, uploadMediaFields().uploaded);
    if (tile.type === "FAILED_ASSET" || status === "failed" || status === "canceled") {
      return { state: "failed", message: transcodeFailureMessage(fileName, media?.nf ?? tile.nf ?? tile.Bf) };
    }
    const uploadedVideo = status === void 0 && uploadedFlag === true && Boolean(media?.id && readMediaUrl(media));
    return !tile.isPending && (status === "success" || uploadedVideo) ? { state: "ready", tile } : { state: "pending" };
  }
  async function waitForVideoTranscode(binding2, input, initial, fileName) {
    const first = videoTranscodeState(initial, fileName);
    if (first.state === "failed") throw new Error(first.message);
    if (first.state === "ready") return first.tile;
    const initialMediaId = cleanMediaId(initial.primaryMediaId);
    const matchesTile = (candidate) => candidate.id === initial.id || initialMediaId !== "" && cleanMediaId(candidate.primaryMediaId) === initialMediaId;
    const refetchTiles = binding2.refetchTiles;
    for (let step = 1; ; step++) {
      input.signal.throwIfAborted();
      await waitForMedia(() => delay(TRANSCODE_POLL_INTERVAL_MS), input.signal);
      if (!input.isCurrent()) throw new Error("The Flow project changed");
      if (refetchTiles && step % TRANSCODE_REFETCH_STEPS === 0) {
        await waitForMedia(() => refetchTiles().catch(() => void 0), input.signal);
        if (!input.isCurrent()) throw new Error("The Flow project changed");
      }
      const current = binding2.tiles().find(matchesTile);
      if (!current) continue;
      const next = videoTranscodeState(current, fileName);
      if (next.state === "failed") throw new Error(next.message);
      if (next.state === "ready") return next.tile;
    }
  }
  async function prepareFile(flow, file, durationField, requireVideoDuration) {
    if (flow.isVideo(file)) {
      const metadata = await flow.videoInfo(file);
      const duration = metadata[durationField];
      if (requireVideoDuration && (!Number.isFinite(duration) || duration < 0)) {
        throw new Error(`Cannot read the video duration of ${file.name}`);
      }
      if (typeof duration === "number" && Number.isFinite(duration) && duration > MAX_VIDEO_SECONDS) {
        throw new Error(`Trim ${file.name} to ${MAX_VIDEO_SECONDS} seconds or less before upload`);
      }
      return { file, video: true, aspectRatio: metadata.aspectRatio };
    }
    const imageSize = await flow.imageSize(file);
    return { file, video: false, imageSize, aspectRatio: imageSize.width / imageSize.height };
  }
  async function confirmFiles({ flow, consent }, files, signal) {
    signal.throwIfAborted();
    const timer = setInterval(() => uploadUiAction("accept_consent"), 250);
    try {
      const accepted = await waitForMedia(() => flow.confirmUpload(consent, files), signal);
      if (accepted.length !== files.length) throw new Error("Flow did not accept the selected files");
    } finally {
      clearInterval(timer);
    }
  }
  async function uploadFile(binding2, input, prepared, progress) {
    const { flow, submit, fields } = binding2;
    const { signal } = input;
    const { file, video, aspectRatio, imageSize } = prepared;
    const [workflow, media] = await waitForMedia(() => Promise.all([flow.id(), flow.id()]), signal);
    signal.throwIfAborted();
    if (!input.isCurrent()) throw new Error("The Flow project changed");
    const pending = (async () => {
      const initial = await new Promise((resolve, reject) => {
        submit({
          type: video ? "upload_video" : "upload_image",
          [fields.project]: input.projectId,
          ...input.collectionId ? { tb: input.collectionId } : {},
          [fields.workflow]: workflow,
          [fields.media]: media,
          fileName: file.name,
          mimeType: file.type || flow.mimeType(file.name) || (video ? "video/mp4" : "application/octet-stream"),
          aspectRatio,
          [fields.file]: file,
          [fields.date]: /* @__PURE__ */ new Date(),
          source: "FILE_PICKER",
          [fields.dimensions]: imageSize,
          [fields.completion]: { resolve, reject }
        });
      });
      return video ? waitForVideoTranscode(binding2, input, initial, file.name) : initial;
    })().finally(() => {
      progress.inFlight = void 0;
    });
    progress.inFlight = pending;
    return waitForMedia(() => pending, signal);
  }
  async function uploadMediaFiles(binding2, input, progress, onUploaded) {
    const { flow, fields } = binding2;
    const { signal } = input;
    signal.throwIfAborted();
    const validation = flow.validateFiles(input.files);
    const accepted = validation[fields.accepted];
    const errors = validation[fields.errors];
    if (accepted.length !== input.files.length) {
      throw new Error(errors.join(" ") || "Flow did not accept all the selected files");
    }
    const prepared = await waitForMedia(
      () => Promise.all(accepted.map(
        (file) => prepareFile(flow, file, fields.duration, input.requireVideoDuration === true)
      )),
      signal
    );
    if (!input.isCurrent()) throw new Error("The Flow project changed");
    await confirmFiles(binding2, accepted, signal);
    for (const item of prepared) {
      progress.file = item.file.name;
      const tile = await uploadFile(binding2, input, item, progress);
      onUploaded(tile, item.file);
      progress.file = void 0;
    }
  }
  function projectWorkspaceRoute(pathname) {
    const match = pathname.match(/\/project\/([^/?#]+)(?:\/collection\/([^/?#]+))?\/?$/);
    if (!match) return void 0;
    return {
      projectId: match[1],
      collectionId: match[2] ? decodeURIComponent(match[2]) : void 0
    };
  }
  function isCurrentPage(page, format, projectId) {
    if (projectWorkspaceRoute(location.pathname)?.projectId !== projectId) return false;
    const project = readOwn(page, format.project);
    return readOwn(readOwn(page, format.lifecycle), format.destroyed) === false && typeof project === "function" && project.call(page) === projectId;
  }
  function findProjectPage(format, projectId) {
    const host = document.querySelector("flow-project-page");
    const type = readOwn(readOwn(window, "default_AiSandboxAngularFrontend"), format.page);
    if (!host || typeof type !== "function") return;
    const matches = (value) => value instanceof type && isCurrentPage(value, format, projectId);
    const page = resolveLView(host)?.find(matches);
    if (page) return page;
    for (const view of runtimeState.ngLViewMap?.values() ?? []) {
      if (!isLiveLView(view) || view[0] !== host) continue;
      const candidate = view.find(matches);
      if (candidate) return candidate;
    }
  }
  async function projectUpload(projectId, session2, fileCount) {
    const files = takeMediaFiles();
    if (!files.length || files.length !== fileCount) return { ok: false, error: "project_upload_files_unavailable" };
    if (libraryUploadPending) return { ok: false, error: "project_upload_pending" };
    const store = projectStore(projectId, session2);
    if (!store) return { ok: false, error: "project_changed" };
    const support = projectUploadCompatibility();
    if (!support.ok) return support;
    const { format } = support;
    const page = findProjectPage(format.page, projectId);
    if (!page) return { ok: false, error: "project_upload_page_not_ready" };
    const binding2 = bindMediaUpload(page, format.media);
    if (!binding2) {
      return projectUploadCompatibility([{
        name: "project_upload_service",
        ok: false,
        detail: "Project upload services"
      }]);
    }
    const collectionId = projectWorkspaceRoute(location.pathname)?.collectionId;
    const isCurrent2 = () => projectStore(projectId, session2) === store && isCurrentPage(page, format.page, projectId);
    const signal = AbortSignal.timeout(MEDIA_UPLOAD_TIMEOUT_MS);
    const progress = {};
    const assets = [];
    let unconfirmed = false;
    libraryUploadPending = true;
    try {
      const input = { projectId, collectionId, isCurrent: isCurrent2, signal, files, requireVideoDuration: true };
      await uploadMediaFiles(binding2, input, progress, (tile, file) => {
        if (!tile?.id || tile.type !== "IMAGE" && tile.type !== "VIDEO") {
          unconfirmed = true;
          throw new Error("Flow did not return a valid uploaded asset");
        }
        assets.push({
          id: tile.id,
          primary_media_id: tile.primaryMediaId,
          name: tile.displayName || file.name,
          kind: tile.type === "VIDEO" ? "video" : "image"
        });
      });
      return { ok: true, project_id: projectId, count: assets.length, assets };
    } catch (error) {
      const interrupted = Boolean(progress.inFlight || unconfirmed || signal.aborted && progress.file);
      return {
        ok: false,
        error: interrupted ? "outcome_unknown" : "project_upload_failed",
        project_id: projectId,
        assets,
        file: progress.file,
        detail: error instanceof Error ? error.message : String(error)
      };
    } finally {
      const release = () => {
        libraryUploadPending = false;
      };
      if (progress.inFlight) void progress.inFlight.then(release, release);
      else release();
    }
  }

  // ts/frontend_compatibility.ts
  function checkOperation(operation, build, checks) {
    const formats = frontendBuild(build)?.operations;
    const format = formats?.[operation];
    const failed = checks.filter(({ ok }) => !ok);
    if (format && failed.length === 0) return { ok: true, format };
    if (!format) {
      failed.unshift({
        name: "verified_build",
        ok: false,
        detail: build === null ? "Build label unavailable" : "Build has no verified format for this operation"
      });
    }
    return { ok: false, error: "unsupported_front_end", build, operation, failed_checks: failed };
  }
  function buildCheck(build) {
    const verified = Boolean(frontendBuild(build));
    return {
      name: "verified_build",
      ok: verified,
      detail: build === null ? "Build label unavailable" : verified ? "verified" : "Unverified Flow front-end build"
    };
  }
  function probeBuild() {
    const build = readBuildLabel();
    const verified = buildCheck(build);
    const checks = [verified];
    const operations = {
      agent_chat: operationStatus(checkOperation("agent_chat", build, [])),
      agent_attachments: operationStatus(checkOperation("agent_attachments", build, [])),
      agent_settings: operationStatus(checkOperation("agent_settings", build, [])),
      project_upload: operationStatus(checkOperation("project_upload", build, [])),
      collection_write: operationStatus(checkOperation("collection_write", build, [])),
      character_bio: operationStatus(checkOperation("character_bio", build, [])),
      asset_trash_store: operationStatus(checkOperation("asset_trash_store", build, []))
    };
    const formats = frontendBuild(build)?.operations;
    const operationsOk = FRONTEND_OPERATIONS.every((name) => !formats?.[name] || operations[name].ok);
    return {
      build,
      ok: verified.ok && checks.every(({ ok }) => ok) && operationsOk,
      checks,
      operations
    };
  }
  function agentChatExportChecks(format, namespace2) {
    return [
      {
        name: "project_page",
        ok: typeof readOwn(namespace2, format.page) === "function",
        detail: "Project workspace class"
      },
      {
        name: "composer",
        ok: typeof readOwn(namespace2, format.composer) === "function",
        detail: "Agent composer service"
      },
      {
        name: "permissions",
        ok: typeof readOwn(namespace2, format.permissions) === "function",
        detail: "Agent permission service"
      },
      {
        name: "questions",
        ok: typeof readOwn(namespace2, format.questions) === "function",
        detail: "Agent question service"
      },
      ...AGENT_EXPORTS.map((name) => {
        const value = readOwn(namespace2, format.exports[name]);
        return {
          name,
          ok: name === "errors" ? value !== null && typeof value === "object" : name === "toolEventGroup" ? Array.isArray(value) : typeof value === "function",
          detail: "Agent frontend export"
        };
      })
    ];
  }
  function agentSettingsExportChecks(format, namespace2) {
    const resolved = resolveSettingsExports(format, namespace2);
    return AGENT_SETTINGS_EXPORTS.map((name) => {
      const value = resolved[name];
      return {
        name,
        ok: name === "modelKey" || name === "videoAspects" ? Array.isArray(value) : name === "aspectLabels" || name === "locale" || name === "updateMethod" ? value !== null && typeof value === "object" : typeof value === "function",
        detail: "Agent settings frontend export"
      };
    });
  }
  function agentChatCompatibility(checks = []) {
    const build = readBuildLabel();
    const format = frontendBuild(build)?.operations.agent_chat;
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    const exports = format ? agentChatExportChecks(format, namespace2) : [];
    return checkOperation("agent_chat", build, [...exports, ...checks]);
  }
  function agentSettingsCompatibility(checks = []) {
    const build = readBuildLabel();
    const format = frontendBuild(build)?.operations.agent_settings;
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    const exports = format ? agentSettingsExportChecks(format, namespace2) : [];
    return checkOperation("agent_settings", build, [...exports, ...checks]);
  }
  function agentAttachmentCompatibility(checks = []) {
    const build = readBuildLabel();
    const format = frontendBuild(build)?.operations.agent_attachments;
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    const exports = format ? [
      ...AGENT_ATTACHMENT_EXPORTS.map((name) => ({
        name,
        ok: typeof readOwn(namespace2, format.exports[name]) === "function",
        detail: "Agent attachment export"
      })),
      {
        name: "upload_consent",
        ok: typeof readOwn(namespace2, format.consent) === "function",
        detail: "Upload consent service"
      }
    ] : [];
    return checkOperation("agent_attachments", build, [...exports, ...checks]);
  }
  function projectUploadCompatibility(checks = []) {
    const build = readBuildLabel();
    const format = frontendBuild(build)?.operations.project_upload;
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    const exports = format ? [
      ...MEDIA_UPLOAD_EXPORTS.map((name) => ({
        name,
        ok: typeof readOwn(namespace2, format.media.exports[name]) === "function",
        detail: "Media upload export"
      })),
      {
        name: "upload_consent",
        ok: typeof readOwn(namespace2, format.media.consent) === "function",
        detail: "Upload consent service"
      },
      {
        name: "project_page",
        ok: typeof readOwn(namespace2, format.page.page) === "function",
        detail: "Project workspace class"
      }
    ] : [];
    return checkOperation("project_upload", build, [...exports, ...checks]);
  }
  function collectionWriteCompatibility() {
    return checkOperation("collection_write", readBuildLabel(), projectWriteChecks("collection"));
  }
  function characterBioCompatibility() {
    return checkOperation("character_bio", readBuildLabel(), projectWriteChecks("project"));
  }
  function assetTrashCompatibility() {
    return checkOperation("asset_trash_store", readBuildLabel(), projectWriteChecks("project"));
  }
  function projectPageOperationChecks(build) {
    const projectId = /\/project\/([^/?#]+)/.exec(location.pathname)?.[1] ?? null;
    const verified = frontendBuild(build);
    if (!projectId || !verified || verified.legacy || !document.querySelector("flow-project-page")) return {};
    const formats = verified.operations;
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    const page = findProjectPage(formats.agent_chat, projectId);
    const pageCheck = {
      name: "project_page_instance",
      ok: Boolean(page),
      detail: page ? "mounted" : "not bound for the active project"
    };
    if (!page) {
      return {
        agent_chat: [pageCheck],
        agent_attachments: [pageCheck],
        agent_settings: [pageCheck],
        project_upload: [pageCheck]
      };
    }
    const injector = readOwn(page, formats.agent_chat.injector);
    const getService = (key) => {
      const token = readOwn(namespace2, key);
      if (typeof token !== "function" || typeof injector?.get !== "function") return null;
      try {
        return injector.get(token, null);
      } catch {
        return null;
      }
    };
    const attachStore = readOwn(page, formats.agent_attachments.store);
    const tileQuery = readOwn(attachStore, formats.agent_attachments.tileQuery);
    const attachDispatcher = readOwn(page, formats.agent_attachments.dispatcher);
    const projectService = getService(formats.agent_settings.exports.projectService);
    const queryClient = readOwn(projectService, formats.agent_settings.queryClient);
    const requestClient = readOwn(projectService, formats.agent_settings.requestClient);
    const uploadDispatcher = readOwn(page, formats.project_upload.media.dispatcher);
    return {
      agent_chat: [
        pageCheck,
        {
          name: "agent_transport",
          ok: Boolean(readOwn(page, formats.agent_chat.transport)),
          detail: "Agent transport service"
        },
        {
          name: "agent_services",
          ok: typeof injector?.get === "function" && Boolean(getService(formats.agent_chat.composer)) && Boolean(getService(formats.agent_chat.permissions)) && Boolean(getService(formats.agent_chat.questions)),
          detail: "Project page injector and Agent services"
        }
      ],
      agent_attachments: [
        pageCheck,
        {
          name: "attachment_store",
          ok: typeof readOwn(attachStore, formats.agent_attachments.tiles) === "function" && typeof readOwn(tileQuery, "data") === "function" && typeof readOwn(tileQuery, "refetch") === "function" && typeof readOwn(attachDispatcher, "mutate") === "function" && Boolean(getService(formats.agent_attachments.consent)),
          detail: "Attachment tile query and upload dispatcher"
        }
      ],
      agent_settings: [
        pageCheck,
        {
          name: "metadata_service",
          ok: typeof queryClient?.queryCache?.find === "function" && typeof requestClient?.mutate === "function",
          detail: "Project metadata query and writer"
        }
      ],
      project_upload: [
        pageCheck,
        {
          name: "project_upload_service",
          ok: Boolean(getService(formats.project_upload.media.consent)) && typeof readOwn(uploadDispatcher, "mutate") === "function",
          detail: "Project upload services"
        }
      ]
    };
  }
  var INCOMPLETE_MEDIA_STATUSES = /* @__PURE__ */ new Set(["pending", "scheduled", "failed", "canceled"]);
  function isUploadedMediaTile(raw, media, namespace2) {
    const fields = uploadMediaFields();
    const qe = readOwn(namespace2, fields.uploadSource);
    const values = [...Object.values(media), ...Object.values(raw)];
    if (typeof qe === "symbol") {
      return values.includes(qe) || readOwn(media, fields.uploaded) === true;
    }
    return values.some((v) => typeof v === "symbol") || readOwn(media, fields.uploaded) === true;
  }
  function isReadableMediaTile(raw, tile, namespace2) {
    if (tile.isPending === true) return true;
    const media = tile.Fb;
    if (!media || typeof media !== "object") return false;
    const hasUrl = Boolean(pickTileUrl(tile));
    if (typeof media.Zc === "string") {
      const status = media.Zc.toLowerCase();
      if (INCOMPLETE_MEDIA_STATUSES.has(status)) return true;
      return status === "success" && hasUrl;
    }
    if (media.Zc !== void 0) return false;
    return isUploadedMediaTile(raw, media, namespace2) && hasUrl;
  }
  function tileLayout(tiles) {
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    let readable = 0;
    let unreadable = 0;
    let seen = 0;
    for (const raw of tiles) {
      if (++seen > 200) break;
      const kind = String(raw?.type ?? "").toUpperCase();
      if (kind !== "IMAGE" && kind !== "VIDEO") continue;
      const tile = legacyTile(raw);
      if (isReadableMediaTile(raw, tile, namespace2)) readable++;
      else unreadable++;
    }
    return {
      name: "tile_layout",
      ok: unreadable === 0,
      detail: readable + unreadable === 0 ? "no media tiles to inspect" : `readable=${readable} unreadable=${unreadable}`
    };
  }
  function assetTrashChecks(tiles) {
    const rawStore = runtimeState.store;
    const store = rawStore?.isCurrent() ? rawStore : null;
    if (rawStore && !store) clearStore();
    const checks = [
      { name: "store_bound", ok: Boolean(store), detail: store ? "bound" : "not bound" },
      {
        name: "tile_map",
        ok: tiles instanceof Map,
        detail: tiles instanceof Map ? `${tiles.size} tiles` : "missing"
      },
      {
        name: "mutator",
        ok: typeof store?.mutate === "function",
        detail: typeof store?.mutate === "function" ? "present" : "missing"
      }
    ];
    if (tiles instanceof Map) checks.push(tileLayout(tiles.values()));
    return checks;
  }
  function operationStatus(result) {
    return { ok: result.ok, failed_checks: result.ok ? [] : result.failed_checks };
  }
  function probeStore() {
    const build = readBuildLabel();
    const verified = buildCheck(build);
    const liveStore = runtimeState.store?.isCurrent() ? runtimeState.store : null;
    const trashChecks = assetTrashChecks(liveStore?.getTileMap());
    const views = runtimeState.ngLViewMap;
    const checks = [
      verified,
      {
        name: "lview_registry",
        ok: views instanceof Map,
        detail: views ? `${views.size} views` : "not captured"
      },
      ...trashChecks
    ];
    const pageChecks = projectPageOperationChecks(build);
    const operations = {
      agent_chat: operationStatus(agentChatCompatibility(pageChecks.agent_chat)),
      agent_attachments: operationStatus(agentAttachmentCompatibility(pageChecks.agent_attachments)),
      agent_settings: operationStatus(agentSettingsCompatibility(pageChecks.agent_settings)),
      project_upload: operationStatus(projectUploadCompatibility(pageChecks.project_upload)),
      collection_write: operationStatus(collectionWriteCompatibility()),
      character_bio: operationStatus(characterBioCompatibility()),
      asset_trash_store: operationStatus(assetTrashCompatibility())
    };
    const formats = frontendBuild(build)?.operations;
    const operationsOk = FRONTEND_OPERATIONS.every((name) => !formats?.[name] || operations[name].ok);
    return {
      build,
      ok: verified.ok && checks.every(({ ok }) => ok) && operationsOk,
      checks,
      operations
    };
  }

  // ts/scene_tiles.ts
  function sceneContents(tile) {
    const format = frontendBuild(readBuildLabel())?.projectStore.scene;
    const clips = (format && readOwn(tile, format.clips)) ?? tile.Oc;
    const history = (format && readOwn(tile, format.history)) ?? tile.Yf;
    const entries = history instanceof Map ? history.entries() : history && typeof history === "object" ? Object.entries(history) : [];
    return {
      clips: Array.isArray(clips) ? clips : [],
      history: new Map(Array.from(entries, ([id, media]) => [String(id), media]))
    };
  }

  // ts/asset_trash.ts
  function isSceneClip(tiles, id) {
    for (const scene of tiles) {
      if (scene.type !== "SCENE") continue;
      const { clips, history } = sceneContents(scene);
      if (clips.some((clip) => String(clip.workflowId) === id) || history.has(id)) return true;
    }
    return false;
  }
  var TRASHABLE_TYPES = /* @__PURE__ */ new Set(["IMAGE", "VIDEO", "CHARACTER", "SCENE", "TEXT_TILE"]);
  async function trashAssetOp(projectId, session2, id) {
    const store = projectStore(projectId, session2);
    let tiles = store && readProjectStore(store);
    if (!store || !tiles) return { ok: false, error: "project_store_changed" };
    const support = assetTrashCompatibility();
    if (!support.ok) return support;
    if (projectMutationPending) return { ok: false, error: "project_mutation_pending" };
    if (projectsToRefresh.has(projectId) || !tiles.has(id)) {
      tiles = await refreshAfterUnknown(store);
      if (!tiles) return { ok: false, error: "project_refresh_failed", project_id: projectId };
    }
    const { format } = support;
    const tile = tiles.get(id);
    if (tile?.type === "COLLECTION") return { ok: false, error: "collection_path_required" };
    if (tile && isTrashedTile(tile)) return { ok: true, method: "already_trashed", confirmed: true };
    if (tile ? tile.isPending || !TRASHABLE_TYPES.has(tile.type ?? "") : !isSceneClip(tiles.values(), id)) {
      return { ok: false, error: "asset_not_found", id };
    }
    const payload = tile ? {
      type: "batch_set_tiles_trashed",
      [format.date]: /* @__PURE__ */ new Date(),
      [format.entries]: [{ [format.tile]: tile, [format.trashed]: true, [format.destination]: { mode: "root" } }]
    } : { type: "batch_delete_tiles", [format.sceneWorkflows]: [id] };
    const after = await mutateAndVerify(store, payload, (fresh) => {
      if (!tile) return !isSceneClip(fresh.values(), id);
      const state = fresh.get(id);
      return !state || isTrashedTile(state);
    });
    const method2 = tile ? `batch_set_tiles_trashed:${format.entries}` : "batch_delete_tiles:scene_clip";
    return after ? { ok: true, method: method2, confirmed: true } : { ok: false, error: "outcome_unknown", stage: method2, project_id: projectId, id };
  }

  // ts/agent_attachments.ts
  function isMediaTile(tile) {
    return tile.type === "IMAGE" || tile.type === "VIDEO";
  }
  function isReadyVariant(variant) {
    if (!variant || typeof variant !== "object") return true;
    const source = readOwn(variant, "source");
    const uploaded = readOwn(variant, uploadMediaFields().uploaded);
    if (uploaded === false) return false;
    const status = legacyMedia(variant).Zc?.toLowerCase();
    if (source === "GENERATED") return status === "success";
    if (source === "UPLOADED" && typeof uploaded === "boolean" && !uploaded) return false;
    return status === void 0 || status === "success";
  }
  function findVariantByMediaId(tile, mediaId, primary) {
    const wanted = cleanMediaId(mediaId);
    if (!wanted) return void 0;
    const inHistory = Array.isArray(tile.history) ? tile.history.find((item) => cleanMediaId(readOwn(item, "id")) === wanted) : void 0;
    if (inHistory) return inHistory;
    const inUpsampled = Array.isArray(tile.yn) ? tile.yn.find((item) => cleanMediaId(readOwn(item, "id")) === wanted) : void 0;
    if (inUpsampled) return inUpsampled;
    return primary && cleanMediaId(readOwn(primary, "id")) === wanted ? primary : void 0;
  }
  function resolveRequestedAsset(tiles, requestedId) {
    const wanted = cleanMediaId(requestedId);
    for (const tile of tiles) {
      if (!tile || isTrashedTile(tile)) continue;
      if (tile.id === requestedId) {
        if (!isMediaTile(tile)) return { tile };
        const container = findMediaContainer(tile)?.[1];
        const variant = tile.primaryMediaId ? findVariantByMediaId(tile, tile.primaryMediaId, container) : container;
        const rawVariantId = readOwn(variant, "id");
        return {
          tile,
          variant,
          variantId: typeof rawVariantId === "string" ? rawVariantId : tile.primaryMediaId
        };
      }
    }
    if (!wanted) return void 0;
    for (const tile of tiles) {
      if (!tile || isTrashedTile(tile) || !isMediaTile(tile)) continue;
      const container = findMediaContainer(tile)?.[1];
      if (tile.primaryMediaId && cleanMediaId(tile.primaryMediaId) === wanted) {
        return {
          tile,
          variant: findVariantByMediaId(tile, tile.primaryMediaId, container),
          variantId: tile.primaryMediaId
        };
      }
      const variant = findVariantByMediaId(tile, wanted, container);
      if (variant) {
        const rawVariantId = readOwn(variant, "id");
        return {
          tile,
          variant,
          variantId: typeof rawVariantId === "string" ? rawVariantId : wanted
        };
      }
    }
    return void 0;
  }
  function projectReference(flow, tile, characterField, variant, variantId) {
    if (!tile || isTrashedTile(tile)) return void 0;
    const character = tile.type === "CHARACTER";
    if (character ? tile.isPending : !isMediaTile(tile)) return void 0;
    if (!character) {
      if (variant ? !isReadyVariant(variant) : tile.isPending) return void 0;
    }
    const containerKey = !character ? findMediaContainer(tile)?.[0] : void 0;
    const history = !character && variant && variantId ? Array.isArray(tile.history) ? tile.history.some((item) => cleanMediaId(readOwn(item, "id")) === cleanMediaId(variantId)) ? tile.history : [...tile.history, variant] : [variant] : void 0;
    const adapted = !character && variant && variantId ? {
      ...tile,
      primaryMediaId: variantId,
      ...containerKey ? { [containerKey]: variant } : {},
      ...history ? { history } : {}
    } : tile;
    const reference = flow.reference(adapted, "REFERENCE");
    if (character) {
      return reference?.mediaType === "CHARACTER" && reference[characterField] === tile.id ? reference : void 0;
    }
    return reference && reference.mediaType !== "CHARACTER" && reference.mediaId && (!variantId || cleanMediaId(reference.mediaId) === cleanMediaId(variantId)) ? reference : void 0;
  }
  function referenceKey(reference, characterField) {
    return reference.mediaType === "CHARACTER" ? `character:${reference[characterField]}` : `media:${reference.mediaId}`;
  }
  async function buildAttachmentMessage(input) {
    const compatibility = agentAttachmentCompatibility();
    if (!compatibility.ok) return compatibility;
    const { format } = compatibility;
    const { fields } = format;
    const exports = Reflect.get(window, "default_AiSandboxAngularFrontend") ?? {};
    const store = input.page[format.store];
    const tiles = store?.[format.tiles];
    const query = store?.[format.tileQuery];
    const upload = input.files.length ? bindMediaUpload(input.page, format) : void 0;
    const checks = [
      {
        name: "project_tiles",
        ok: typeof tiles === "function",
        detail: "Project tile signal"
      }
    ];
    if (input.assetIds.length > 0) {
      checks.push({
        name: "project_tile_query",
        ok: typeof query?.data === "function" && typeof query?.refetch === "function",
        detail: "Project tile query"
      });
    }
    if (input.files.length > 0) {
      checks.push({
        name: "upload_service",
        ok: upload !== void 0,
        detail: "Project upload services"
      });
    }
    const checked = agentAttachmentCompatibility(checks);
    if (!checked.ok) return checked;
    const flow = Object.fromEntries(
      Object.entries(format.exports).map(([name, key]) => [name, exports[key]])
    );
    const uploadedAssetIds = [];
    const { signal } = input;
    const progress = {};
    try {
      if (input.assetIds.length > 0 && query) {
        const result = await waitForMedia(() => query.refetch(), signal);
        if (readOwn(result, "status") === "error" || !query.data())
          return {
            ok: false,
            error: "agent_attachment_assets_unavailable"
          };
      }
      if (!input.isCurrent())
        return { ok: false, error: "agent_project_changed" };
      const projectTiles = tiles();
      const references = /* @__PURE__ */ new Map();
      for (const id of input.assetIds) {
        const matched = resolveRequestedAsset(projectTiles, id);
        const reference = matched ? projectReference(flow, matched.tile, fields.character, matched.variant, matched.variantId) : void 0;
        if (!reference)
          return {
            ok: false,
            error: "agent_attachment_unavailable",
            asset_id: id
          };
        references.set(referenceKey(reference, fields.character), reference);
      }
      if (upload) {
        await uploadMediaFiles(upload, input, progress, (tile, file) => {
          uploadedAssetIds.push(tile.id);
          const reference = projectReference(flow, tile, fields.character);
          if (!reference || reference.mediaType === "CHARACTER") {
            throw new Error(`Flow could not attach ${file.name} after upload`);
          }
          references.set(referenceKey(reference, fields.character), reference);
        });
      }
      signal.throwIfAborted();
      if (!input.isCurrent())
        return {
          ok: false,
          error: "agent_project_changed",
          uploaded_asset_ids: uploadedAssetIds
        };
      return {
        ok: true,
        message: flow.message({
          [fields.text]: flow.text(input.message),
          [fields.references]: [...references.values()]
        }),
        uploaded_asset_ids: uploadedAssetIds
      };
    } catch (error) {
      return {
        ok: false,
        error: signal.aborted ? "agent_attachment_timeout" : "agent_attachment_failed",
        detail: error instanceof Error ? error.message : String(error),
        uploaded_asset_ids: uploadedAssetIds,
        file_in_progress: progress.inFlight || signal.aborted ? progress.file : void 0
      };
    }
  }

  // ts/agent_settings.ts
  var COLD_QUERY_TIMEOUT_MS = 5e3;
  var COLD_QUERY_GRACE_MS = 250;
  var COLD_QUERY_POLL_MS = 50;
  function cachedQueryData(client, key) {
    const query = client?.queryCache?.find?.({ queryKey: key, exact: true });
    const data = readOwn(readOwn(query, "state"), "data");
    if (data !== void 0) return data;
    const legacy = readOwn(client, "ha");
    return typeof legacy === "function" ? legacy(key) : void 0;
  }
  var SettingsInputError = class extends Error {
  };
  var settingsWritePending = false;
  function service(injector, token) {
    try {
      return injector.get?.(token);
    } catch {
      return void 0;
    }
  }
  function isCatalogue(value) {
    const items = readOwn(value, "og");
    return Array.isArray(readOwn(items, "XH")) && Array.isArray(readOwn(items, "vo")) && Boolean(readOwn(value, "Wx"));
  }
  function resolveQueryClient(injector, page) {
    const support = agentSettingsCompatibility();
    if (support.ok) {
      const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
      const token = readOwn(namespace2, support.format.exports.projectService);
      if (typeof token === "function") {
        const project = service(injector, token);
        const client = readOwn(project, support.format.queryClient);
        if (typeof client?.queryCache?.find === "function") return client;
      }
    }
    for (const value of Object.values(page ?? {})) {
      if (!value || typeof value !== "object") continue;
      const direct = value;
      if (typeof direct.queryCache?.find === "function") return direct;
      for (const nested of Object.values(value)) {
        const candidate = nested;
        if (typeof candidate?.queryCache?.find === "function") return candidate;
      }
    }
    return void 0;
  }
  async function waitForQuerySettlement(options2) {
    const { client, queryKey, ready, canContinue, extraPending, signal } = options2;
    if (ready() || !canContinue() || signal?.aborted) return;
    const start = Date.now();
    const deadline = start + COLD_QUERY_TIMEOUT_MS;
    const graceDeadline = start + COLD_QUERY_GRACE_MS;
    while (Date.now() < deadline && canContinue() && !signal?.aborted) {
      if (ready()) return;
      const query = client?.queryCache?.find?.({ queryKey, exact: true });
      const status = query?.state?.status;
      const fetchStatus = query?.state?.fetchStatus;
      const activeObserver = typeof query?.isActive === "function" ? query.isActive() : Date.now() < graceDeadline;
      const queryPending = Boolean(
        query ? fetchStatus === "fetching" || status === "pending" && activeObserver : client?.queryCache?.find && Date.now() < graceDeadline
      );
      if (!queryPending && !extraPending?.()) break;
      const remaining = Math.max(1, Math.min(COLD_QUERY_POLL_MS, deadline - Date.now()));
      await delay(remaining);
    }
  }
  async function modelContext(flow, client, injector, isCurrent2, adaptCatalogue) {
    const tierService = service(injector, flow.serviceTier);
    const locale = service(injector, flow.locale);
    const models = service(injector, flow.modelService);
    const cached = cachedQueryData(client, flow.modelKey);
    let catalogue = adaptCatalogue ? adaptCatalogue(cached) : cached;
    const loadCatalogue = !isCatalogue(catalogue) && models && typeof models === "object" ? flow.fetchModels(models).catch(() => void 0) : Promise.resolve(catalogue);
    const waitTier = tierService ? waitForQuerySettlement({
      client,
      queryKey: ["CREDITS"],
      ready: () => tierService.serviceTier?.() !== void 0,
      canContinue: isCurrent2,
      extraPending: () => tierService.isPending?.() === true
    }) : Promise.resolve();
    const [resolvedCatalogue] = await Promise.all([loadCatalogue, waitTier]);
    catalogue = resolvedCatalogue;
    return {
      flow,
      catalogue: isCatalogue(catalogue) ? catalogue : void 0,
      tier: tierService?.serviceTier?.() ?? 1,
      locale: typeof locale === "string" ? locale : "en-US"
    };
  }
  function ratios(flow, type) {
    const image = type === "image";
    const names = image ? Object.keys(flow.aspectLabels) : flow.videoAspects;
    return names.map((name) => ({
      name,
      label: flow.aspectLabels[name].label,
      code: image ? flow.imageAspect(name) : flow.videoAspect(name)
    }));
  }
  function options({ flow, catalogue, tier, locale }, type, ratio) {
    if (!catalogue) return [];
    return flow.modelOptions({
      Mw: type === "image" ? catalogue.og.XH : catalogue.og.vo,
      serviceTier: tier,
      filters: { Jl: [1], aspectRatio: ratio.name },
      locale
    });
  }
  function savedModel(state, type) {
    return type === "image" ? state.PH().rR().QY() : state.PH().sR().ZY();
  }
  function defaults(state, type) {
    return type === "image" ? state.PH().rR() : state.PH().sR();
  }
  function savedRatio(flow, type, native) {
    const choices = ratios(flow, type);
    return choices.find(({ code }) => code === native.Pg()) ?? choices.find(({ label }) => label === "16:9") ?? choices[0];
  }
  function effectiveModel(models, type, ratio, saved) {
    const { flow, catalogue, tier } = models;
    const fallback = catalogue && flow.defaultModel({ Wx: catalogue.Wx, serviceTier: tier, type });
    return flow.selectModel({ Nba: saved || fallback, options: options(models, type, ratio) }) ?? "";
  }
  function defaultsView(state, models, type) {
    const native = defaults(state, type);
    const ratio = savedRatio(models.flow, type, native);
    const choices = /* @__PURE__ */ new Map();
    for (const aspect of ratios(models.flow, type)) {
      for (const { Zf: id, displayName: name, isDisabled } of options(models, type, aspect)) {
        if (isDisabled) continue;
        const model = choices.get(id) ?? { id, name, aspect_ratios: [] };
        model.aspect_ratios.push(aspect.label);
        choices.set(id, model);
      }
    }
    return {
      model: effectiveModel(models, type, ratio, savedModel(state, type)) || null,
      aspect_ratio: ratio.label,
      output_count: native.bz() || (type === "image" ? 2 : 1),
      available_models: [...choices.values()]
    };
  }
  function memoryView(card) {
    return {
      id: card.getId(),
      title: card.Ww(),
      description: card.xl(),
      enabled: card.Vl(),
      image_media_ids: card.mB(),
      character_ids: card.KH(),
      likeness_ids: card.MH()
    };
  }
  function confirmPolicy(state) {
    return state.NL() === 2 ? "never" : "always";
  }
  function settingsView(state, models) {
    return {
      confirm_before_generating: confirmPolicy(state),
      image_defaults: defaultsView(state, models, "image"),
      video_defaults: defaultsView(state, models, "video"),
      memory: state.QH().ML().map(memoryView)
    };
  }
  function setMessage(flow, parent, field2, child) {
    flow.message(parent, child.constructor, field2, flow.finish(child));
  }
  function changeDefaults(context, update, state, type, patch) {
    const { flow } = context;
    const image = type === "image";
    const native = defaults(state, type);
    const ratio = patch.aspect_ratio == null ? savedRatio(flow, type, native) : ratios(flow, type).find(({ label }) => label === patch.aspect_ratio?.trim());
    if (!ratio) throw new SettingsInputError(`Unsupported ${type} aspect ratio: ${patch.aspect_ratio}`);
    const model = patch.model?.trim();
    if (model != null || patch.aspect_ratio != null) {
      if (!context.catalogue) throw new SettingsInputError("Flow model catalogue is unavailable");
      const selected = model ?? effectiveModel(
        context,
        type,
        savedRatio(flow, type, native),
        savedModel(state, type)
      );
      if (!options(context, type, ratio).some((option) => option.Zf === selected && !option.isDisabled)) {
        throw new SettingsInputError(`Select an available ${type} model for ${ratio.label}`);
      }
    }
    const generation = update.metadata.PH().clone();
    const changed = image ? state.PH().rR().clone() : state.PH().sR().clone();
    if (model != null) {
      if ("YN" in changed) changed.YN(model);
      else changed.cO(model);
      update.verify.push((fresh) => savedModel(fresh, type) === model);
    }
    if (patch.aspect_ratio != null) {
      changed.setAspectRatio(ratio.code);
      update.verify.push((fresh) => defaults(fresh, type).Pg() === ratio.code);
    }
    const count = patch.output_count;
    if (count != null) {
      flow.integer(changed, 3, count);
      update.verify.push((fresh) => defaults(fresh, type).bz() === count);
    }
    setMessage(flow, generation, image ? 1 : 2, changed);
    setMessage(flow, update.metadata, 3, generation);
    update.paths.push(`default_generation_settings.${type}_defaults`);
  }
  function changeMemory(flow, update, state, patch) {
    const memory = state.QH().clone();
    const cards = [...memory.ML()];
    const id = patch.action === "create" ? crypto.randomUUID() : patch.id;
    const index = cards.findIndex((card) => card.getId() === id);
    if (patch.action !== "create" && index < 0) throw new SettingsInputError("Memory card not found");
    if (patch.action === "delete") {
      cards.splice(index, 1);
    } else {
      const card = patch.action === "create" ? new flow.card() : cards[index].clone();
      const fields = patch.card;
      if (patch.action === "create") flow.string(card, 1, id);
      if (fields.title != null) flow.string(card, 2, fields.title);
      if (fields.description != null) flow.string(card, 3, fields.description);
      if (fields.enabled != null || patch.action === "create") flow.boolean(card, 4, fields.enabled ?? true);
      if (fields.image_media_ids != null) flow.strings(card, 5, [...new Set(fields.image_media_ids)]);
      if (fields.character_ids != null) flow.strings(card, 6, [...new Set(fields.character_ids)]);
      if (fields.likeness_ids != null) flow.strings(card, 7, [...new Set(fields.likeness_ids)]);
      if (patch.action === "create") cards.unshift(flow.finish(card));
      else cards[index] = flow.finish(card);
    }
    const expected = cards.find((card) => card.getId() === id);
    update.verify.push((fresh) => {
      const observed = fresh.QH().ML().find((card) => card.getId() === id);
      return expected && observed ? JSON.stringify(memoryView(observed)) === JSON.stringify(memoryView(expected)) : expected === observed;
    });
    flow.setMemoryEnabled(memory, cards.some((card) => card.Vl()));
    flow.setCards(memory, cards);
    setMessage(flow, update.metadata, 2, memory);
    update.paths.push("project_brief");
    update.memoryId = id;
  }
  function prepareUpdate(state, models, patch) {
    const { flow } = models;
    const update = { metadata: new flow.settings(), paths: [], verify: [] };
    const policy = patch.confirm_before_generating;
    if (policy != null) {
      flow.enumValue(update.metadata, 4, policy === "never" ? 2 : 1);
      update.paths.push("credit_spend_approval_policy");
      update.verify.push((fresh) => confirmPolicy(fresh) === policy);
    }
    if (patch.image_defaults) changeDefaults(models, update, state, "image", patch.image_defaults);
    if (patch.video_defaults) changeDefaults(models, update, state, "video", patch.video_defaults);
    if (patch.memory) changeMemory(flow, update, state, patch.memory);
    return update;
  }
  function encodeUpdate(flow, projectId, update, wire) {
    const request = new flow.request();
    const mask = flow.maskPaths(new flow.mask(), update.paths);
    flow.string(request, 1, `projects/${projectId}`);
    setMessage(flow, request, 2, update.metadata);
    setMessage(flow, request, 3, mask);
    return settingsRequest(flow, flow.finish(request), wire);
  }
  async function agentSettingsOp(context, patch) {
    const support = agentSettingsCompatibility();
    if (!support.ok) return support;
    const { format } = support;
    const { injector, isCurrent: isCurrent2, projectId } = context;
    const namespace2 = readOwn(window, "default_AiSandboxAngularFrontend");
    const native = resolveSettingsExports(format, namespace2);
    const project = service(injector, native.projectService);
    const client = readOwn(project, format.queryClient);
    const request = readOwn(project, format.requestClient);
    const compatibility = agentSettingsCompatibility([{
      name: "metadata_service",
      ok: typeof client?.queryCache?.find === "function" && typeof request?.mutate === "function",
      detail: "Project metadata query and writer"
    }]);
    if (!compatibility.ok) return compatibility;
    const { flow, settings, catalogue } = agentSettingsWire(native, format.wire);
    if (settingsWritePending) return { ok: false, error: "agent_settings_write_pending" };
    if (patch) settingsWritePending = true;
    try {
      const key = flow.projectKey(projectId);
      const find = () => client?.queryCache?.find?.({ queryKey: key, exact: true });
      let query = find();
      for (let attempt = 0; !query && attempt < 20 && isCurrent2(); attempt++) {
        await delay(100);
        query = find();
      }
      if (!isCurrent2()) return { ok: false, error: "agent_project_changed" };
      if (!query || query.queryKey[0] !== "PROJECT" || query.queryKey[1] !== projectId || typeof query.fetch !== "function") {
        return { ok: false, error: "agent_settings_not_ready" };
      }
      const metadataQuery = query;
      const read = async () => settings(metadataSettings(
        await metadataQuery.fetch(void 0, { cancelRefetch: true }),
        format.wire
      ));
      const state = await read();
      const models = await modelContext(flow, client ?? {}, injector, isCurrent2, catalogue);
      if (!isCurrent2()) return { ok: false, error: "agent_project_changed" };
      if (!patch) return { ok: true, settings: settingsView(state, models) };
      if (!request?.mutate) return { ok: false, error: "agent_settings_not_ready" };
      const update = prepareUpdate(state, models, patch);
      const payload = encodeUpdate(flow, projectId, update, format.wire);
      try {
        await request.mutate(payload);
        for (let attempt = 0; attempt < 3 && isCurrent2(); attempt++) {
          const fresh = await read();
          if (isCurrent2() && update.verify.every((verify) => verify(fresh))) {
            return { ok: true, confirmed: true, settings: settingsView(fresh, models), memory_id: update.memoryId };
          }
          if (attempt < 2) await delay(250);
        }
      } catch {
      }
      return {
        ok: false,
        error: "outcome_unknown",
        project_id: projectId,
        stage: "update_settings",
        memory_id: update.memoryId
      };
    } catch (error) {
      if (error instanceof SettingsInputError) {
        return { ok: false, error: "invalid_agent_settings", detail: error.message };
      }
      return { ok: false, error: "agent_settings_read_failed", project_id: projectId };
    } finally {
      if (patch) settingsWritePending = false;
    }
  }

  // ts/agent_turns.ts
  var STORED_TURN_IN_PROGRESS = 1;
  var LEGACY_PERMISSION_ID = "legacy-permission";
  function isSupersededPlan(blocks2, index) {
    return blocks2.slice(index + 1).some(
      (block) => block.type === "plan" || block.type === "a2ui" || block.type === "permission" || block.type === "question" || block.type === "text" && block.content.trim().length > 0
    );
  }
  function isLaterOutputBlock(block) {
    switch (block.type) {
      case "text":
        return block.content.trim().length > 0;
      case "a2ui":
      case "plan":
        return true;
      case "permission":
        return block.card.Vz !== void 0;
      case "question":
        return block.card.Qj !== void 0;
      default:
        return false;
    }
  }
  function expiredElicitationError(blocks2, active) {
    if (active) return void 0;
    let lastIndex = -1;
    let lastKind;
    for (let i = 0; i < blocks2.length; i++) {
      const block = blocks2[i];
      if (block.type === "permission" && block.card.source === "elicitation" && block.card.Vz === void 0 && block.card.Ls === true) {
        lastIndex = i;
        lastKind = "permission";
      } else if (block.type === "question" && block.card.Qj === void 0 && block.card.Ls === true) {
        lastIndex = i;
        lastKind = "question";
      }
    }
    if (lastIndex < 0 || !lastKind) return void 0;
    if (blocks2.slice(lastIndex + 1).some(isLaterOutputBlock)) return void 0;
    return lastKind === "permission" ? "Generation approval timed out." : "Question request timed out.";
  }
  function pendingActions(blocks2, active, latest) {
    const actions = [];
    for (let index = 0; index < blocks2.length; index++) {
      const block = blocks2[index];
      if (active && block.type === "permission" && block.card.source === "elicitation" && block.card.Vz === void 0 && !block.card.Ls && !block.card.isDisabled) {
        const { id, summary } = block.card;
        actions.push({
          type: "permission",
          action_id: id,
          image_count: summary.joa,
          video_count: summary.loa,
          credits: summary.qsa
        });
      }
      if (active && block.type === "question" && block.card.Qj === void 0 && !block.card.Ls) {
        actions.push({
          type: "question",
          action_id: block.card.id,
          questions: block.card.Qm.map((q) => ({
            question_id: q.fk,
            text: q.dt,
            multiple: q.cj,
            allows_text: q.options.every((o) => typeof o.rma !== "boolean") || q.options.some((o) => o.rma === true),
            options: q.options.map((o) => ({
              option_id: o.zq,
              label: o.label,
              allows_text: o.rma === true,
              ...typeof o.recommended === "boolean" ? { recommended: o.recommended } : {}
            }))
          }))
        });
      }
      if (!active && latest && block.type === "plan" && !isSupersededPlan(blocks2, index)) {
        actions.push({
          type: "plan",
          action_id: block.Gz.XDa || "plan",
          title: block.Gz.title,
          description: block.Gz.FOa,
          decisions: ["run_full_plan", "previz"]
        });
      }
    }
    return actions;
  }
  function storedStatus(state) {
    switch (state) {
      case STORED_TURN_IN_PROGRESS:
        return "in_progress";
      case 2:
      case 4:
        return "completed";
      case 3:
        return "failed";
      case 5:
        return "stopped";
      default:
        return "unknown";
    }
  }
  function legacyTurnMedia(flow, turn) {
    const ids = /* @__PURE__ */ new Set();
    for (const message of turn.Yu) {
      for (const event of flow.turns(message, flow.toolEventType, 2)) {
        const result = flow.oneOf(
          event,
          flow.toolResultType,
          5,
          flow.toolEventGroup
        );
        if (!result) continue;
        for (const row of flow.resultItems(result)) {
          const media = flow.structFields(row).get("media_id");
          if (media) ids.add(flow.valueString(media));
        }
      }
    }
    return [...ids].filter(Boolean);
  }
  function formatTurn(context, id, turn, position) {
    const { number, status, active, latest } = position;
    const [user, reply] = context.flow.reply({ turn, XJ: number - 1, yc: active });
    const blocks2 = reply.Oh ?? turn.Tf?.Oh ?? [];
    const rawError = reply.errorMessage ?? turn.errorMessage;
    const timeoutError = status !== "stopped" && status !== "in_progress" ? expiredElicitationError(blocks2, active) : void 0;
    const pending = pendingActions(
      blocks2,
      active,
      latest && status === "completed" && !timeoutError
    );
    const legacyRequest = reply.jna ?? context.transport.ka.Ma().get(id);
    if (!active && latest && status === "completed" && !timeoutError && legacyRequest) {
      pending.push({
        type: "permission",
        action_id: LEGACY_PERMISSION_ID,
        image_count: legacyRequest.joa,
        video_count: legacyRequest.loa,
        credits: legacyRequest.qsa
      });
    }
    const media = [...turn.Tf?.Bx ?? []].map(([mediaId, item]) => ({
      media_id: mediaId,
      status: item.status,
      error: item.errorCode
    }));
    if (!turn.Tf) {
      for (const mediaId of legacyTurnMedia(context.flow, turn)) {
        media.push({ media_id: mediaId, status: "success", error: void 0 });
      }
    }
    const effectiveStatus = pending.length > 0 ? "action_required" : timeoutError ? "failed" : status;
    return {
      turn: number,
      status: effectiveStatus,
      response_id: reply.ci,
      connected: effectiveStatus === "in_progress" ? active : void 0,
      user: {
        text: user.text,
        attachment_media_ids: user.Gh?.length ? user.Gh.map(({ mediaId }) => mediaId) : void 0,
        attachment_character_ids: user.Uy?.length ? user.Uy.map(({ Nc }) => Nc) : void 0
      },
      assistant: {
        text: reply.text,
        media,
        rich_content: blocks2.flatMap((b) => b.type === "a2ui" ? [b.round] : [])
      },
      pending_actions: pending,
      error: timeoutError ?? rawError
    };
  }
  function conversation(context, id, stored) {
    const local = context.transport.ka.ha().get(id);
    const inProgress = local?.xe;
    const count = Math.max(
      stored.length,
      (local?.Vh.length ?? 0) + (inProgress ? 1 : 0)
    );
    const liveNumber = inProgress && local ? local.Vh.length + 1 : void 0;
    return Array.from({ length: count }, (_, i) => {
      const saved = stored[i];
      const prior = local?.Vh[i];
      const number = i + 1;
      const latest = number === count;
      if (inProgress && number === liveNumber) {
        return formatTurn(context, id, inProgress, {
          number,
          status: "in_progress",
          active: true,
          latest
        });
      }
      const state = saved?.getState();
      if (saved && (!prior || state !== void 0 && state !== STORED_TURN_IN_PROGRESS)) {
        return formatTurn(context, id, context.flow.decode(saved), {
          number,
          status: storedStatus(state ?? 0),
          active: false,
          latest
        });
      }
      if (!prior) throw new Error("Flow did not return a complete turn list");
      const status = prior.errorMessage === void 0 ? "completed" : prior.errorMessage === context.flow.errors.IC ? "stopped" : "failed";
      return formatTurn(context, id, prior, {
        number,
        status,
        active: false,
        latest
      });
    });
  }
  function loadStoredTurns(context, sessionId, turns) {
    const { flow, transport } = context;
    const local = transport.ka.ha().get(sessionId);
    if (turns.length > (local?.Vh.length ?? 0)) {
      flow.hydrate(transport.ka, {
        sessionId,
        BF: turns.map(flow.decode),
        hka: false,
        xe: null
      });
    }
  }
  function questionAnswers(action, answers) {
    if (answers.length === 0) return [];
    const seen = /* @__PURE__ */ new Set();
    const results = [];
    for (const answer of answers) {
      const question = action.questions.find(
        (q) => q.question_id === answer.question_id
      );
      const text = answer.text?.trim() || void 0;
      const options2 = new Set(answer.option_ids);
      if (!question || seen.has(answer.question_id) || options2.size !== answer.option_ids.length || !question.multiple && options2.size > 1 || !text && options2.size === 0 || text && !question.allows_text || [...options2].some(
        (id) => !question.options.some((o) => o.option_id === id)
      )) {
        return null;
      }
      seen.add(answer.question_id);
      results.push({ fk: answer.question_id, VN: [...options2], HY: text });
    }
    return results;
  }

  // ts/agent_wire.ts
  function receive(value, fields) {
    return {
      ...value,
      ...Object.fromEntries(Object.entries(fields).map(([key, name]) => [key, Reflect.get(value, name)]))
    };
  }
  function send(value, fields) {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [fields[key] ?? key, item]));
  }
  function permissionSummary(value, format) {
    if (!value || typeof value !== "object") return void 0;
    const { qsa, joa, loa } = receive(value, format.permissionSummary);
    if (typeof qsa === "number" && typeof joa === "number" && typeof loa === "number") {
      return { qsa, joa, loa };
    }
  }
  function blocks(value, format) {
    if (!Array.isArray(value)) return void 0;
    return value.map((block) => {
      switch (block.type) {
        case "permission": {
          const card = receive(block.card, format.permissionCard);
          return { ...block, card: { ...card, summary: permissionSummary(card.summary, format) } };
        }
        case "question": {
          const card = receive(block.card, format.questionCard);
          const questions = card.Qm.map((question) => {
            const data = receive(question, format.question);
            return {
              ...data,
              options: data.options.map((option) => {
                const adapted = receive(option, format.option);
                return {
                  ...adapted,
                  rma: format.option.rma ? Boolean(adapted.rma) : void 0,
                  recommended: format.option.recommended ? Boolean(adapted.recommended) : void 0
                };
              })
            };
          });
          return { ...block, card: { ...card, Qm: questions } };
        }
        case "plan":
          return { type: "plan", Gz: receive(Reflect.get(block, format.planBlock), format.plan) };
        default:
          return block;
      }
    });
  }
  function method(service2, name) {
    const value = service2 && Reflect.get(service2, name);
    return typeof value === "function" ? value.bind(service2) : void 0;
  }
  function adaptAgentWire(native, format) {
    if (!format) return native;
    const { flow, transport, questions } = native;
    const trackTurn = /* @__PURE__ */ new WeakMap();
    const wireTurn = (turn) => trackTurn.get(turn) ?? turn;
    const turnView = (turn) => {
      const data = receive(turn, format.turn);
      if (data.Tf && typeof data.Tf === "object") {
        const stream = receive(data.Tf, format.stream);
        data.Tf = { ...stream, Oh: blocks(stream.Oh, format) };
      }
      const view = data;
      trackTurn.set(view, turn);
      return view;
    };
    const nativeStore = transport?.ka;
    const stop = method(transport, format.methods.stop);
    const remove = method(transport, format.methods.deleteSession);
    const rename2 = method(transport, format.methods.renameSession);
    const clear = method(nativeStore, format.methods.clearSession);
    const requests = method(nativeStore, format.methods.permissions);
    const answer = method(questions, format.methods.answer);
    const busy = method(transport, format.methods.busy ?? "la");
    if (!stop || !remove || !rename2 || !clear || !requests || !answer || !busy || !nativeStore || typeof nativeStore.ha !== "function" || typeof transport.sendMessage !== "function") return;
    return {
      questions: {
        OA: (request) => answer(send({
          ...request,
          Qj: request.Qj.map((item) => send(item, format.answer))
        }, format.questionRequest))
      },
      transport: {
        ha: transport.ha,
        la: () => busy(),
        yL: remove,
        W1: rename2,
        ev: stop,
        sendMessage: (request) => transport.sendMessage(send(request, format.send)),
        ka: {
          ha: () => ({ get: (id) => {
            const session2 = nativeStore.ha().get(id);
            if (!session2) return void 0;
            const view = receive(session2, format.session);
            return { Vh: view.Vh.map(turnView), xe: view.xe ? turnView(view.xe) : null };
          } }),
          Ma: () => {
            const summaries = /* @__PURE__ */ new Map();
            for (const [id, value] of requests()) {
              const summary = permissionSummary(value, format);
              if (summary) summaries.set(id, summary);
            }
            return summaries;
          },
          yL: clear
        }
      },
      flow: {
        ...flow,
        init: (_, id, projectId) => flow.init(transport, id, projectId),
        sessionList: (_, projectId) => flow.sessionList(transport, projectId),
        readSession: (_, id) => flow.readSession(transport, id),
        resume: (_, request) => flow.resume(transport, send(request, format.resume)),
        decode: (stored) => turnView(flow.decode(stored)),
        hydrate: (_, request) => flow.hydrate(nativeStore, send({
          ...request,
          BF: request.BF.map(wireTurn)
        }, format.hydrate)),
        clearLegacyRequest: (_, request) => flow.clearLegacyRequest(nativeStore, request),
        reply: (request) => {
          const [user, reply] = flow.reply(send({ ...request, turn: wireTurn(request.turn) }, format.formatTurn));
          const decodedUser = receive(user, format.user);
          if (Array.isArray(decodedUser.Uy)) {
            decodedUser.Uy = decodedUser.Uy.map((reference) => receive(reference, format.character));
          }
          const decodedReply = receive(reply, format.reply);
          decodedReply.Oh = blocks(decodedReply.Oh, format);
          decodedReply.jna = permissionSummary(decodedReply.jna, format);
          return [decodedUser, decodedReply];
        },
        permission: (service2, request) => flow.permission(service2, send(request, format.permissionRequest)),
        plan: (_, request) => flow.plan(transport, send({
          ...request,
          VE: send(request.VE, format.planChoice)
        }, format.planRequest)),
        errors: receive(flow.errors, format.errors)
      }
    };
  }

  // ts/agent_chat.ts
  var AGENT_SURFACE = "SIDE_PANEL";
  var PERMISSION_DECISIONS = {
    approve: { code: 1, label: "Approve" },
    approve_and_remember: { code: 2, label: "Always approve" },
    deny: { code: 3, label: "Reject" }
  };
  var PLAN_DECISIONS = {
    run_full_plan: { aja: 1, label: "Run full plan" },
    previz: { aja: 2, label: "Previz" }
  };
  var binding;
  function failure(error, context = {}) {
    return { ok: false, error, ...context };
  }
  function namespace() {
    return Reflect.get(window, "default_AiSandboxAngularFrontend") ?? {};
  }
  function onProject(projectId) {
    return location.pathname.match(/(?:^|\/)project\/([^/]+)\/?$/)?.[1] === projectId;
  }
  function liveBinding(projectId) {
    if (!binding || binding.projectId !== projectId || !onProject(projectId))
      return;
    const { page, format } = binding;
    const life = Reflect.get(page, format.lifecycle);
    if (life?.[format.destroyed] !== false) return;
    const project = Reflect.get(page, format.project);
    if (typeof project === "function" && project.call(page) === projectId)
      return binding;
  }
  function agentBound(projectId) {
    return liveBinding(projectId) !== void 0;
  }
  function agentBusy(projectId) {
    const bound = liveBinding(projectId);
    return Boolean(bound && (bound.transport.ha.size > 0 || settingsWritePending));
  }
  function agentStatus(projectId) {
    const build = readBuildLabel();
    if (!onProject(projectId) || build === null)
      return failure("agent_page_not_ready");
    const format = frontendBuild(build)?.operations.agent_chat;
    if (format && !document.querySelector("flow-project-page") && typeof namespace()[format.page] !== "function")
      return failure("agent_page_not_ready");
    const result = agentChatCompatibility();
    return result.ok ? { ok: true } : result;
  }
  function agentPrototype() {
    const compatibility = agentChatCompatibility();
    if (!compatibility.ok) return null;
    const type = namespace()[compatibility.format.page];
    return typeof type === "function" ? type.prototype : null;
  }
  function bindAgent(instances, projectId) {
    const compatibility = agentChatCompatibility();
    if (!compatibility.ok || !onProject(projectId)) return false;
    const format = compatibility.format;
    for (const page of instances) {
      const life = page[format.lifecycle];
      const project = page[format.project];
      if (life?.[format.destroyed] !== false || typeof project !== "function")
        continue;
      try {
        if (project.call(page) !== projectId) continue;
        const nativeTransport = page[format.transport];
        const ns = namespace();
        const injector = page[format.injector];
        const composer = injector?.get?.(ns[format.composer]);
        const canSendField = format.canSend ?? "wb";
        const permissions = injector?.get?.(ns[format.permissions]);
        const nativeQuestions = injector?.get?.(ns[format.questions]);
        if (!nativeTransport || !nativeQuestions) continue;
        const exports = Object.fromEntries(
          Object.entries(format.exports).map(([key, name]) => [key, ns[name]])
        );
        const services = adaptAgentWire({
          flow: exports,
          transport: nativeTransport,
          questions: nativeQuestions
        }, format.wire);
        if (!services) continue;
        const { transport, questions, flow } = services;
        if (!injector || !(transport.ha instanceof Map) || typeof transport.ka?.ha !== "function" || typeof transport.ka.Ma !== "function" || typeof transport.ka.yL !== "function" || typeof transport.sendMessage !== "function" || typeof transport.la !== "function" || typeof transport.yL !== "function" || typeof transport.W1 !== "function" || typeof transport.ev !== "function" || typeof questions?.OA !== "function" || !permissions || typeof composer?.[canSendField] !== "function")
          continue;
        binding = {
          projectId,
          format,
          page,
          injector,
          transport,
          questions,
          permissions,
          flow,
          canSend: () => composer[canSendField]() === true,
          drafts: binding?.page === page ? binding.drafts : /* @__PURE__ */ new Set()
        };
        return true;
      } catch {
      }
    }
    return false;
  }
  async function agentAllocate(projectId) {
    const bound = liveBinding(projectId);
    if (!bound) return failure("agent_project_changed");
    const { id } = await bound.flow.allocate();
    return { ok: true, session_id: id };
  }
  async function savedSessions(bound) {
    const { flow, transport, projectId } = bound;
    const rows = flow.rows(
      await flow.sessionList(transport, projectId).queryFn()
    );
    return rows.map((row) => {
      const metadata = flow.metadata(row);
      const sessionId = flow.string(row, 1);
      bound.drafts.delete(sessionId);
      return {
        session_id: sessionId,
        title: metadata ? flow.string(metadata, 1) : "",
        persisted: true
      };
    });
  }
  function draftSession(sessionId) {
    return { session_id: sessionId, title: "", persisted: false };
  }
  async function getSession(bound, sessionId) {
    if (bound.drafts.has(sessionId) && bound.transport.ha.has(sessionId))
      return draftSession(sessionId);
    const saved = (await savedSessions(bound)).find(
      (session2) => session2.session_id === sessionId
    );
    return saved ?? (bound.drafts.has(sessionId) ? draftSession(sessionId) : void 0);
  }
  async function savedTurns(bound, session2) {
    if (!session2.persisted) return [];
    const { flow, transport } = bound;
    return flow.turns(
      await flow.readSession(transport, session2.session_id),
      flow.turnType,
      2
    );
  }
  async function canSendReady(bound, signal) {
    if (bound.canSend()) return true;
    const client = resolveQueryClient(bound.injector, bound.page);
    await waitForQuerySettlement({
      client,
      queryKey: ["PROJECT_DETAILS", bound.projectId],
      ready: () => bound.canSend(),
      canContinue: () => liveBinding(bound.projectId) === bound,
      signal
    });
    return bound.canSend();
  }
  async function readyToSend(bound, signal) {
    const allowed = await canSendReady(bound, signal);
    return liveBinding(bound.projectId) === bound && allowed && bound.transport.ha.size === 0 && !bound.transport.la();
  }
  async function send2(bound, session2, saved, input) {
    const { flow, transport, projectId } = bound;
    const id = session2.session_id;
    const { text, attachments, permission } = input;
    const canSend = await readyToSend(bound, attachments?.signal);
    if (liveBinding(projectId) !== bound) return failure("agent_project_changed");
    const local = transport.ka.ha().get(id);
    if (!canSend || local?.xe || saved.at(-1)?.getState() === STORED_TURN_IN_PROGRESS)
      return failure("agent_turn_active_or_unavailable");
    if (!session2.persisted && local?.Vh.length)
      return failure("agent_session_not_saved", { session_id: id });
    const prepared = attachments ? await buildAttachmentMessage({
      page: bound.page,
      projectId,
      isCurrent: () => liveBinding(projectId) === bound,
      message: text,
      ...attachments
    }) : void 0;
    if (prepared && !prepared.ok) return prepared;
    const uploadResult = prepared?.uploaded_asset_ids.length ? { uploaded_asset_ids: prepared.uploaded_asset_ids } : {};
    if (!session2.persisted) {
      bound.drafts.add(id);
      flow.init(transport, id, projectId);
    } else {
      loadStoredTurns(bound, id, saved);
    }
    const number = Math.max(saved.length, local?.Vh.length ?? 0) + 1;
    let envelope = prepared?.message;
    if (!envelope) {
      const part = flow.finish(flow.setText(flow.mutable(flow.newPart()), text));
      const content = flow.finish(
        flow.setParts(flow.mutable(flow.newContent()), [part])
      );
      envelope = flow.finish(
        flow.setContent(flow.mutable(flow.newEnvelope()), content)
      );
    }
    try {
      await transport.sendMessage({
        ua: projectId,
        Fb: id,
        Oe: envelope,
        Gn: number,
        hi: AGENT_SURFACE,
        Aq: permission
      });
    } catch {
      return failure("outcome_unknown", {
        session_id: id,
        turn: number,
        ...uploadResult
      });
    }
    if (permission !== void 0)
      flow.clearLegacyRequest(transport.ka, { sessionId: id });
    const result = conversation(bound, id, saved).find(
      (item) => item.turn === number
    );
    return result ? { ok: true, ...session2, turn: result, ...uploadResult } : failure("agent_submission_not_observed", {
      session_id: id,
      turn: number,
      ...uploadResult
    });
  }
  async function respond(bound, req, session2, stored) {
    const id = session2.session_id;
    const current = conversation(bound, id, stored).at(-1);
    const action = current?.turn === req.turn && current?.pending_actions.find((item) => item.action_id === req.action_id);
    if (!action) return failure("agent_action_not_pending");
    if (action.type === "permission") {
      const decision = req.decision && PERMISSION_DECISIONS[req.decision];
      if (!decision) return failure("invalid_agent_permission_decision");
      if (action.action_id === LEGACY_PERMISSION_ID) {
        const canSend = await readyToSend(bound);
        if (liveBinding(bound.projectId) !== bound)
          return failure("agent_project_changed");
        if (!canSend)
          return failure("agent_turn_active_or_unavailable");
        bound.flow.legacyDecision(bound.permissions, decision.code);
        return send2(bound, session2, stored, {
          text: decision.label,
          permission: decision.code
        });
      }
      bound.flow.permission(bound.permissions, {
        sessionId: id,
        Ig: action.action_id,
        action: decision.code
      });
    } else if (action.type === "question") {
      const answers = req.answers && questionAnswers(action, req.answers);
      if (!answers) return failure("invalid_agent_question_answers");
      bound.questions.OA({
        sessionId: id,
        Ig: action.action_id,
        Qj: answers,
        hi: AGENT_SURFACE
      });
    } else {
      const canSend = await readyToSend(bound);
      if (liveBinding(bound.projectId) !== bound)
        return failure("agent_project_changed");
      if (!canSend || stored.at(-1)?.getState() === STORED_TURN_IN_PROGRESS)
        return failure("agent_turn_active_or_unavailable");
      const plan = req.decision && PLAN_DECISIONS[req.decision];
      if (!plan) return failure("invalid_agent_plan_decision");
      loadStoredTurns(bound, id, stored);
      bound.flow.plan(bound.transport, {
        ua: bound.projectId,
        Fb: id,
        VE: plan,
        hi: AGENT_SURFACE
      });
      const turn = conversation(bound, id, stored).at(-1);
      if (!turn || turn.turn !== (req.turn ?? 0) + 1)
        return failure("agent_submission_not_observed", {
          session_id: id,
          turn: (req.turn ?? 0) + 1
        });
      return { ok: true, ...session2, turn };
    }
    return {
      ok: true,
      ...session2,
      turn: conversation(bound, id, stored).at(-1)
    };
  }
  async function sendUserMessage(bound, request, id, files) {
    const assetIds = request.asset_ids?.map((id2) => id2.trim()) ?? [];
    const signal = assetIds.length || files.length ? AbortSignal.timeout(MEDIA_UPLOAD_TIMEOUT_MS) : void 0;
    const input = {
      text: request.message ?? "",
      attachments: signal ? { assetIds, files, signal } : void 0
    };
    if (request.action === "create_session")
      return send2(bound, draftSession(id), [], input);
    try {
      const session2 = await waitForMedia(
        () => getSession(bound, id),
        signal
      );
      if (!session2) return failure("agent_session_not_found", { session_id: id });
      const stored = bound.transport.ha.has(id) ? [] : await waitForMedia(() => savedTurns(bound, session2), signal);
      if (liveBinding(bound.projectId) !== bound)
        return failure("agent_project_changed");
      return send2(bound, session2, stored, input);
    } catch (error) {
      if (signal?.aborted) {
        return failure("agent_attachment_timeout", { session_id: id });
      }
      throw error;
    }
  }
  async function agentOp(request) {
    const files = takeMediaFiles();
    if (files.length !== (request.file_count ?? 0))
      return failure("agent_attachment_files_unavailable");
    const bound = liveBinding(request.project_id);
    if (!bound) return failure("agent_project_changed");
    const { projectId, transport } = bound;
    if (request.action === "get_settings" || request.action === "update_settings") {
      if (request.action === "update_settings" && transport.ha.size > 0)
        return failure("agent_turn_active");
      return agentSettingsOp({
        projectId,
        injector: bound.injector,
        isCurrent: () => liveBinding(projectId) === bound
      }, request.settings ?? void 0);
    }
    const id = request.session_id;
    if (request.action === "list_sessions") {
      const [saved, canSend] = await Promise.all([
        savedSessions(bound),
        canSendReady(bound)
      ]);
      if (liveBinding(projectId) !== bound)
        return failure("agent_project_changed");
      return {
        ok: true,
        project_id: projectId,
        can_send: canSend,
        sessions: [...Array.from(bound.drafts, draftSession), ...saved]
      };
    }
    if (!id) return failure("agent_session_id_required");
    if (request.action === "create_session" || request.action === "send_message") {
      return sendUserMessage(bound, request, id, files);
    }
    const session2 = await getSession(bound, id);
    if (!session2) return failure("agent_session_not_found", { session_id: id });
    if (!liveBinding(projectId)) return failure("agent_project_changed");
    if (request.action === "rename_session" || request.action === "delete_session") {
      if (transport.ha.has(id)) return failure("agent_turn_active");
      if (!session2.persisted)
        return failure("agent_session_not_saved", { session_id: id });
      if (request.action === "rename_session") {
        const title = request.title?.trim() ?? "";
        await transport.W1(id, title, projectId);
        return { ok: true, ...session2, title };
      }
      await transport.yL(id);
      transport.ka.yL(id);
      return { ok: true, ...session2, deleted: true };
    }
    const live = transport.ha.has(id);
    const stored = live ? [] : await savedTurns(bound, session2);
    if (!liveBinding(projectId)) return failure("agent_project_changed");
    if (request.action === "respond")
      return respond(bound, request, session2, stored);
    if (request.action === "resume") {
      const last = stored.at(-1);
      const canSend = await readyToSend(bound);
      if (liveBinding(projectId) !== bound)
        return failure("agent_project_changed");
      if (!last || stored.length !== request.turn || last.getState() !== STORED_TURN_IN_PROGRESS || !canSend)
        return failure("agent_turn_cannot_resume");
      if (!bound.flow.resume(transport, {
        Fb: id,
        ua: projectId,
        BF: stored,
        TM: last
      }))
        return failure("agent_turn_cannot_resume");
      return {
        ok: true,
        ...session2,
        turn: conversation(bound, id, stored).at(-1)
      };
    }
    if (request.action === "stop") {
      const current = transport.ka.ha().get(id);
      if (!transport.ha.has(id) || !current?.xe || current.Vh.length + 1 !== request.turn)
        return failure("agent_turn_not_active");
      transport.ev(id);
      const turn = conversation(bound, id, stored).at(-1);
      return { ok: true, ...session2, turn };
    }
    const turns = conversation(bound, id, stored);
    if (request.action === "get_turn") {
      const turn = turns.find((item) => item.turn === request.turn);
      return turn ? { ok: true, ...session2, turn } : failure("agent_turn_not_found");
    }
    const end = request.before_turn ? Math.min(request.before_turn - 1, turns.length) : turns.length;
    const start = Math.max(0, end - (request.limit ?? 20));
    return {
      ok: true,
      ...session2,
      turns: turns.slice(start, end),
      next_before_turn: start > 0 ? start + 1 : null
    };
  }

  // ts/composer.ts
  var TEXTBOX_SELECTOR = '.ProseMirror[contenteditable="true"], [role="textbox"][contenteditable="true"], [contenteditable="true"], textarea';
  var AGENT_COMPOSER = "flow-agent-panel, .agent-panel-wrapper, flow-creative-agent-prompt-box";
  function composerTextbox(root, edit) {
    return Array.from(root?.querySelectorAll(TEXTBOX_SELECTOR) ?? []).find(
      (el) => el instanceof HTMLElement && el.getClientRects().length > 0 && !isDisabledProp(el) && (edit || !el.closest(AGENT_COMPOSER))
    ) ?? null;
  }
  function findTextbox(editFlag) {
    const scopedSelector = editFlag ? "flow-edit-video-prompt-box, flow-editor-page, flow-scene-builder" : "flow-prompt-box flow-base-prompt-box, flow-prompt-box";
    return composerTextbox(document.querySelector(scopedSelector), editFlag) || composerTextbox(document, editFlag);
  }
  async function ensureEditComposer() {
    const found = findTextbox(true);
    if (found) return found;
    const pill = Array.from(
      document.querySelectorAll("flow-editor-page button, flow-stage-action-pills button")
    ).find(
      (button) => isVisibleEnabled(button) && /^(?:edit\s*)?edit$/i.test(elText(button).trim())
    );
    if (!pill) return null;
    pill.click();
    for (let attempt = 0; attempt < 30; attempt++) {
      const textbox = findTextbox(true);
      if (textbox) return textbox;
      await delay(100);
    }
    return null;
  }
  async function ensureManualComposer() {
    const clicked = /* @__PURE__ */ new WeakSet();
    const hosts = /* @__PURE__ */ new WeakSet();
    for (let attempt = 0; attempt < 40; attempt++) {
      const prompt = document.querySelector("flow-prompt-box");
      const textbox = composerTextbox(prompt, false);
      if (textbox) return textbox;
      const panel = document.querySelector("flow-agent-panel, .agent-panel-wrapper");
      const close = Array.from(panel?.querySelectorAll('button, [role="button"]') ?? []).find(
        (button) => isVisibleEnabled(button) && /^(close(?: (?:agent )?panel)?|switch to manual|exit agent)$/i.test(
          (button.getAttribute("aria-label") || elText(button)).trim()
        )
      );
      const toggle = Array.from(prompt?.querySelectorAll(
        'flow-agent-mode-toggle-chip button[aria-pressed="true"], flow-agent-mode-switch button[aria-pressed="true"], flow-creative-agent-prompt-box flow-agent-mode-toggle-chip button'
      ) ?? []).find(isVisibleEnabled);
      const control = [close, toggle].find(
        (button) => Boolean(button && !clicked.has(button))
      );
      if (control) {
        clicked.add(control);
        await withLViewMapCapture(async () => {
          control.click();
          await delay(100);
        });
        continue;
      }
      if (prompt) {
        const host = findPromptBoxHost(findProjectPageInstance());
        if (host && !hosts.has(host)) {
          hosts.add(host);
          try {
            const inAgent = typeof host.Nl === "function" ? host.Nl() : typeof host.Sk === "function" ? host.Sk() : false;
            if (inAgent) {
              if (typeof host.Xu === "function") host.Xu();
              else if (typeof host.Tx === "function") host.Tx();
            }
          } catch {
          }
        }
      }
      await delay(100);
    }
    return null;
  }
  function findProjectPageInstance() {
    const pageName = frontendBuild(readBuildLabel())?.operations.project_upload?.page.page ?? "uu";
    const pageCtor = readOwn(readOwn(window, "default_AiSandboxAngularFrontend"), pageName);
    const isProjPage = (cand) => {
      if (!cand || typeof cand !== "object" || cand instanceof Node) return false;
      if (typeof pageCtor === "function" && cand instanceof pageCtor) return true;
      const obj = cand;
      return Boolean(obj.Qa) && (typeof obj.he?.mutate === "function" || typeof obj.ub?.mutate === "function") || typeof obj.NF === "function" || typeof obj.jQ === "function";
    };
    const scanLv = (lv) => Array.isArray(lv) ? lv.find((c) => isProjPage(c)) || null : null;
    const pgEl = document.querySelector("flow-project-page");
    if (pgEl) {
      let p = resolveLView(pgEl);
      for (let d = 0; d < 6 && Array.isArray(p); d += 1) {
        const hit = scanLv(p);
        if (hit) return hit;
        p = Array.isArray(p[3]) ? p[3] : Array.isArray(p[15]) ? p[15] : null;
      }
    }
    if (runtimeState.ngLViewMap instanceof Map) {
      for (const lv of runtimeState.ngLViewMap.values()) {
        if (!isLiveLView(lv)) continue;
        const hit = scanLv(lv);
        if (hit) return hit;
      }
    }
    return null;
  }
  function isPromptBoxHost(cand) {
    if (!cand || typeof cand !== "object" || cand instanceof Node) return false;
    const obj = cand;
    return typeof obj.Xu === "function" && typeof obj.Nl === "function" || typeof obj.Tx === "function" && typeof obj.Sk === "function";
  }
  function findPromptBoxHost(projPage) {
    if (projPage) {
      const getHost = typeof projPage.NF === "function" ? projPage.NF : typeof projPage.jQ === "function" ? projPage.jQ : null;
      if (getHost) {
        try {
          const host = getHost.call(projPage);
          if (isPromptBoxHost(host)) return host;
        } catch {
        }
      }
    }
    const scanLvForHost = (lv) => {
      if (!Array.isArray(lv)) return null;
      for (const cand of lv) {
        if (isPromptBoxHost(cand)) return cand;
        if (Array.isArray(cand) && typeof cand[1] === "object") {
          for (const sub of cand) {
            if (isPromptBoxHost(sub)) return sub;
          }
        }
      }
      return null;
    };
    const pbEl = document.querySelector("flow-prompt-box");
    if (pbEl) {
      const pbNodes = [
        pbEl,
        pbEl.firstElementChild,
        pbEl.querySelector("flow-prompt-box-drop-zone"),
        pbEl.querySelector("flow-prompt-box-instruction-card-wrapper"),
        pbEl.querySelector("flow-base-prompt-box"),
        pbEl.querySelector("flow-creative-agent-prompt-box")
      ].filter((n) => Boolean(n));
      for (const node of pbNodes) {
        let p = resolveLView(node);
        for (let d = 0; d < 6 && Array.isArray(p); d += 1) {
          const hit = scanLvForHost(p);
          if (hit) return hit;
          p = Array.isArray(p[3]) ? p[3] : Array.isArray(p[15]) ? p[15] : null;
        }
      }
    }
    if (runtimeState.ngLViewMap instanceof Map) {
      for (const lv of runtimeState.ngLViewMap.values()) {
        if (!isLiveLView(lv)) continue;
        const hit = scanLvForHost(lv);
        if (hit) return hit;
      }
    }
    return null;
  }
  function isBasePromptBoxInst(cand) {
    if (!cand || typeof cand !== "object" || cand instanceof Node) return false;
    const obj = cand;
    const hasSubmit = typeof obj.Gp === "function" || typeof obj.Wn === "function";
    const hasCanSubmit = typeof obj.wf === "function" || typeof obj.qf === "function";
    const hasEditor = typeof obj.IU === "function" || typeof obj.CQ === "function";
    const hasOverlay = typeof obj.rN?.set === "function" || typeof obj.VJ?.set === "function";
    return Boolean(
      obj.Qa && (hasSubmit && hasCanSubmit || hasCanSubmit && (hasEditor || hasOverlay) || hasEditor && hasSubmit)
    );
  }
  function scanElementForBasePromptBox(startEl) {
    if (!startEl) return null;
    let cur = startEl;
    for (let depth = 0; depth < 6 && cur; depth += 1) {
      let lv = resolveLView(cur);
      for (let pDepth = 0; pDepth < 6 && Array.isArray(lv); pDepth += 1) {
        for (const cand of lv) {
          if (isBasePromptBoxInst(cand)) return cand;
        }
        lv = Array.isArray(lv[3]) ? lv[3] : Array.isArray(lv[15]) ? lv[15] : null;
      }
      cur = cur.parentElement;
    }
    return null;
  }
  function findLiveBasePromptBox(editFlag, promptBoxHost) {
    if (!editFlag) {
      if (promptBoxHost) {
        const getManualBox = typeof promptBoxHost.zr === "function" ? promptBoxHost.zr : typeof promptBoxHost.mt === "function" ? promptBoxHost.mt : null;
        if (getManualBox) {
          try {
            const direct = getManualBox.call(promptBoxHost);
            if (isBasePromptBoxInst(direct)) return direct;
          } catch {
          }
        }
      }
      return scanElementForBasePromptBox(
        document.querySelector("flow-prompt-box flow-base-prompt-box")
      );
    }
    return scanElementForBasePromptBox(
      document.querySelector(
        "flow-edit-video-prompt-box flow-base-prompt-box, flow-edit-video-prompt-box"
      )
    );
  }
  function isWarningElementVisible(el, excludeAgent) {
    if (!(el instanceof HTMLElement) || !el.isConnected) return false;
    if (el.closest('[hidden], [aria-hidden="true"]')) return false;
    if (excludeAgent && el.closest(AGENT_COMPOSER)) return false;
    const style = window.getComputedStyle(el);
    if (style.display === "none" || style.visibility === "hidden") return false;
    if (el.getClientRects().length > 0) return true;
    for (const child of el.querySelectorAll("*")) {
      if (!(child instanceof HTMLElement)) continue;
      const childStyle = window.getComputedStyle(child);
      if (childStyle.display !== "none" && childStyle.visibility !== "hidden" && child.getClientRects().length > 0) {
        return true;
      }
    }
    return false;
  }
  function findComposerWarning(roots, excludeAgent = true) {
    for (const root of roots) {
      const warnings = Array.from(
        root.querySelectorAll(
          "flow-credit-warning-button, flow-high-demand-warning-button"
        )
      );
      const hit = warnings.find((el) => isWarningElementVisible(el, excludeAgent));
      if (!hit) continue;
      const tag = hit.tagName.toLowerCase();
      const kind = tag === "flow-credit-warning-button" ? "credit" : "high_demand";
      const innerBtn = hit.querySelector('button, [role="button"]');
      const tooltip = readAngularTooltip(hit) || readAngularTooltip(innerBtn);
      const aria = (hit.getAttribute("aria-label") || innerBtn?.getAttribute("aria-label") || "").trim();
      const text = elText(hit).split(/\r?\n/).map((s) => s.trim()).filter((s) => s && !/^(?:warning|error|bolt|info|spark|upgrade)$/i.test(s)).join(" ");
      const detail = tooltip || aria || text || (kind === "credit" ? "Insufficient Flow AI credits" : "Google Flow model is under high demand");
      return { kind, detail };
    }
    return null;
  }
  function settingsOpen() {
    return Boolean(
      document.querySelector(
        '.settings-content-overlay, flow-prompt-box-settings, [aria-label="Mode"], [aria-label="Aspect ratio"], [aria-label="Output count"], button[aria-label="Select model family"]'
      )
    );
  }
  async function closeModelMenu() {
    for (let step = 0; step < 3; step += 1) {
      if (!document.querySelector(
        ".flow-model-picker-panel, .settings-menu-backdrop"
      )) {
        break;
      }
      const menuBackdrop = document.querySelector(".settings-menu-backdrop");
      if (menuBackdrop instanceof HTMLElement) {
        menuBackdrop.click();
      } else {
        document.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "Escape",
            code: "Escape",
            keyCode: 27,
            which: 27,
            bubbles: true,
            cancelable: true
          })
        );
      }
      for (let i = 0; i < 8; i += 1) {
        if (!document.querySelector(
          ".flow-model-picker-panel, .settings-menu-backdrop"
        )) {
          break;
        }
        await delay(50);
      }
    }
  }
  async function closeSettingsAndMenus() {
    await closeModelMenu();
    if (!settingsOpen()) return;
    const baseEl = document.querySelector(
      "flow-prompt-box flow-base-prompt-box, flow-base-prompt-box"
    );
    const findBaseInst = (lv) => {
      for (const cand of lv) {
        if (cand && typeof cand === "object" && !(cand instanceof Node) && (typeof cand.rN?.set === "function" || typeof cand.VJ?.set === "function")) {
          return cand;
        }
      }
      return null;
    };
    let baseInst = findLiveBasePromptBox(
      false,
      findPromptBoxHost(findProjectPageInstance())
    );
    if (baseInst && typeof baseInst.rN?.set !== "function" && typeof baseInst.VJ?.set !== "function") {
      baseInst = null;
    }
    if (!baseInst && baseEl) {
      let p = resolveLView(baseEl);
      for (let d = 0; d < 6 && Array.isArray(p); d += 1) {
        baseInst = findBaseInst(p);
        if (baseInst) break;
        p = Array.isArray(p[3]) ? p[3] : Array.isArray(p[15]) ? p[15] : null;
      }
    }
    if (!baseInst && runtimeState.ngLViewMap instanceof Map) {
      for (const lv of runtimeState.ngLViewMap.values()) {
        if (!isLiveLView(lv)) continue;
        baseInst = findBaseInst(lv);
        if (baseInst) break;
      }
    }
    const overlaySignal = typeof baseInst?.rN?.set === "function" ? baseInst.rN : typeof baseInst?.VJ?.set === "function" ? baseInst.VJ : null;
    if (overlaySignal?.set) {
      try {
        overlaySignal.set(false);
      } catch {
      }
      await delay(80);
    }
    if (settingsOpen()) {
      const sBtn = document.querySelector(
        'flow-prompt-box button[aria-label="Settings trigger"], button[aria-label="Settings trigger"]'
      );
      if (isVisibleEnabled(sBtn)) {
        sBtn.click();
        await delay(80);
      }
    }
    if (settingsOpen()) {
      document.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "Escape",
          code: "Escape",
          keyCode: 27,
          which: 27,
          bubbles: true,
          cancelable: true
        })
      );
    }
    for (let i = 0; i < 10; i += 1) {
      if (!settingsOpen() && !document.querySelector(".cdk-overlay-backdrop, .settings-content-overlay")) {
        break;
      }
      await delay(50);
    }
  }

  // ts/prompt_writer.ts
  function isPmTransaction(val) {
    if (!val || typeof val !== "object") return false;
    const candidate = val;
    return typeof candidate.replaceWith === "function" && !(candidate.type && candidate.content);
  }
  function findPmTransaction(state) {
    if (!state || typeof state !== "object") return null;
    const trProp = readOwn(state, "tr");
    if (isPmTransaction(trProp)) return trProp;
    const ujProp = readOwn(state, "uj");
    if (isPmTransaction(ujProp)) return ujProp;
    const fiProp = readOwn(state, "Fi");
    if (isPmTransaction(fiProp)) return fiProp;
    const seen = /* @__PURE__ */ new Set();
    let cur = state;
    for (let d = 0; cur && cur !== Object.prototype && d < 3; d++) {
      let names = [];
      try {
        names = Object.getOwnPropertyNames(cur);
      } catch {
        break;
      }
      for (const k of names) {
        if (seen.has(k) || k === "constructor" || k === "doc" || k === "schema" || k === "selection") {
          continue;
        }
        seen.add(k);
        const val = readOwn(state, k);
        if (isPmTransaction(val)) return val;
      }
      cur = Object.getPrototypeOf(cur);
    }
    return null;
  }
  function isPmViewStruct(cand) {
    if (!cand || typeof cand !== "object") return false;
    const view = cand;
    return Boolean(
      view.state && view.state.schema && view.state.doc && findPmTransaction(view.state)
    );
  }
  function findPmViewInRichEditor(cand) {
    if (!cand || typeof cand !== "object" || cand instanceof Node) return null;
    if (isPmViewStruct(cand)) return cand;
    const tbVal = readOwn(cand, "Tb");
    if (isPmViewStruct(tbVal)) return tbVal;
    const thVal = readOwn(cand, "th");
    if (isPmViewStruct(thVal)) return thVal;
    let fallback = null;
    for (const k of Object.keys(cand)) {
      const slotVal = readOwn(cand, k);
      if (isPmViewStruct(slotVal)) {
        if (readOwn(slotVal, "dom")) return slotVal;
        fallback ??= slotVal;
      } else if (slotVal && typeof slotVal === "object" && !(slotVal instanceof Node)) {
        const subTb = readOwn(slotVal, "Tb");
        if (isPmViewStruct(subTb)) return subTb;
        const subTh = readOwn(slotVal, "th");
        if (isPmViewStruct(subTh)) return subTh;
      }
    }
    return fallback;
  }
  async function writePromptBox(tb, rawText, opts = {}) {
    const text = String(rawText ?? "");
    if (tb instanceof HTMLTextAreaElement || tb instanceof HTMLInputElement) {
      setNativeValue(tb, text);
      return { ok: tb.value === text, tier: "textarea" };
    }
    const expectedPrefix = text.trim().slice(0, 24);
    const hasWritten = () => !expectedPrefix || (tb.textContent || "").includes(expectedPrefix);
    const applyToPmView = (pmView, raw) => {
      if (!isPmViewStruct(pmView)) return false;
      const tr = findPmTransaction(pmView.state);
      if (!tr) return false;
      try {
        const schema = pmView.state.schema;
        const lines = raw.replace(/\r\n?/g, "\n").split("\n");
        const inlineNodes = [];
        for (let i = 0; i < lines.length; i++) {
          if (lines[i]) inlineNodes.push(schema.text(lines[i]));
          if (i < lines.length - 1) {
            const hb = typeof schema.node === "function" ? schema.node("hard_break") : schema.nodes?.hard_break?.create?.();
            if (hb) inlineNodes.push(hb);
          }
        }
        const para = typeof schema.node === "function" ? schema.node("paragraph", null, inlineNodes) : schema.nodes?.paragraph?.create?.(null, inlineNodes);
        if (!para) return false;
        const nextTr = tr.replaceWith(0, pmView.state.doc.content.size, para);
        const dispatchFns = [];
        const dispatchTxFns = [];
        const updateStateFns = [];
        if (typeof pmView.dispatch === "function") {
          const dispatch = pmView.dispatch;
          dispatchFns.push((t) => dispatch(t));
        }
        if (typeof pmView.Qd === "function") {
          const qd = pmView.Qd;
          dispatchFns.push((t) => qd(t));
        }
        let cur = pmView;
        for (let d = 0; cur && cur !== Object.prototype && d < 3; d++) {
          let names = [];
          try {
            names = Object.getOwnPropertyNames(cur);
          } catch {
            break;
          }
          for (const k of names) {
            if (k === "constructor" || k === "dispatch" || k === "Qd") {
              continue;
            }
            const fn = readOwn(cur, k);
            if (typeof fn === "function" && fn.length === 1) {
              let src = "";
              try {
                src = fn.toString();
              } catch {
                src = "";
              }
              if (/dispatchTransaction/.test(src)) {
                dispatchTxFns.push((t) => fn.call(pmView, t));
              } else if (/\.apply\(|updateState/.test(src)) {
                updateStateFns.push((t) => fn.call(pmView, t));
              }
            }
          }
          cur = Object.getPrototypeOf(cur);
        }
        dispatchFns.push(...dispatchTxFns, ...updateStateFns);
        if (typeof pmView.Td === "function") {
          const td = pmView.Td;
          dispatchFns.push((t) => td.call(pmView, t));
        }
        const prevState = pmView.state;
        for (const callDispatch of dispatchFns) {
          try {
            callDispatch(nextTr);
            if (pmView.state !== prevState || hasWritten()) {
              return true;
            }
          } catch {
          }
        }
      } catch {
        return false;
      }
      return false;
    };
    async function capturePromptControllers(rootEl) {
      let richEditor2 = null;
      let pmViewFound2 = null;
      let promptState2 = null;
      if (opts.liveUx) {
        if (opts.liveUx.Qa && (typeof opts.liveUx.Qa.Gp === "function" || typeof opts.liveUx.Qa.Wn === "function")) {
          promptState2 = opts.liveUx.Qa;
        }
        try {
          const getEditor = typeof opts.liveUx.IU === "function" ? opts.liveUx.IU : typeof opts.liveUx.CQ === "function" ? opts.liveUx.CQ : null;
          const re = getEditor ? getEditor.call(opts.liveUx) : null;
          const view2 = findPmViewInRichEditor(re);
          if (re && view2) {
            richEditor2 = re;
            pmViewFound2 = view2;
          }
        } catch {
        }
      }
      const extractFromLView = (lv) => {
        if (!Array.isArray(lv)) return;
        for (let i = 0; i < lv.length; i++) {
          let cand;
          try {
            cand = lv[i];
          } catch {
            continue;
          }
          if (!cand || typeof cand !== "object" || cand instanceof Node) {
            continue;
          }
          try {
            const editorGetter = readOwn(cand, "IU") ?? readOwn(cand, "CQ");
            if (!pmViewFound2 && typeof editorGetter === "function") {
              const re = editorGetter.call(cand);
              const view2 = findPmViewInRichEditor(re);
              if (re && view2) {
                richEditor2 = re;
                pmViewFound2 = view2;
              }
            }
            if (!pmViewFound2) {
              if (isPmViewStruct(cand)) {
                pmViewFound2 = cand;
              } else {
                const view2 = findPmViewInRichEditor(cand);
                if (view2) {
                  richEditor2 = cand;
                  pmViewFound2 = view2;
                }
              }
            }
          } catch {
          }
          try {
            if (!promptState2) {
              const qaVal = readOwn(cand, "Qa");
              const ownApply = readOwn(cand, "Gp") ?? readOwn(cand, "Wn");
              const ownValidator = readOwn(cand, "Ff") ?? readOwn(cand, "lf");
              if (qaVal && (typeof qaVal.Gp === "function" || typeof qaVal.Wn === "function")) {
                promptState2 = qaVal;
              } else if (typeof ownApply === "function" && ownValidator && typeof ownValidator.isValid === "function") {
                promptState2 = cand;
              }
            }
          } catch {
          }
          if (pmViewFound2 && promptState2) return;
        }
      };
      const scanResolvedTree = () => {
        const defaultSeeds = [
          document.querySelector("flow-rich-text-editor"),
          document.querySelector("flow-edit-video-prompt-box"),
          document.querySelector("flow-base-prompt-box")
        ];
        const extraSeeds = Array.isArray(opts.seeds) ? opts.seeds : defaultSeeds;
        const startSeeds = [
          rootEl,
          rootEl.closest("flow-rich-text-editor"),
          rootEl.closest("flow-base-prompt-box"),
          rootEl.closest("flow-edit-video-prompt-box"),
          rootEl.closest("flow-creative-agent-prompt-box"),
          rootEl.closest("flow-applet-prompt-box"),
          rootEl.closest("flow-prompt-box"),
          rootEl.closest("flow-character-prompt-box"),
          rootEl.closest("flow-edit-character-footer"),
          ...extraSeeds
        ].filter((el) => Boolean(el));
        for (const seed of startSeeds) {
          let cur = seed;
          for (let depth = 0; depth < 8 && cur; depth++) {
            let p2 = resolveLView(cur);
            for (let pDepth = 0; pDepth < 6 && Array.isArray(p2); pDepth++) {
              extractFromLView(p2);
              if (pmViewFound2 && promptState2) return;
              p2 = Array.isArray(p2[3]) ? p2[3] : Array.isArray(p2[15]) ? p2[15] : null;
            }
            cur = cur.parentElement;
          }
        }
      };
      scanResolvedTree();
      if ((!pmViewFound2 || !promptState2) && !(runtimeState.ngLViewMap instanceof Map)) {
        const sBtn = opts.trySettingsClick !== false ? document.querySelector('button[aria-label="Settings trigger"]') : null;
        if (isVisibleEnabled(sBtn)) {
          await withLViewMapCapture(async () => {
            sBtn.click();
            await delay(80);
          });
          if (typeof opts.onCloseSettings === "function") {
            await opts.onCloseSettings();
          } else {
            document.dispatchEvent(
              new KeyboardEvent("keydown", {
                key: "Escape",
                code: "Escape",
                keyCode: 27,
                which: 27,
                bubbles: true,
                cancelable: true
              })
            );
            await delay(60);
            if (document.querySelector(
              '.settings-content-overlay, [aria-label="Aspect ratio"], button[aria-label="Select model family"]'
            ) && isVisibleEnabled(sBtn)) {
              sBtn.click();
              await delay(60);
            }
          }
        } else {
          const scope = (opts.hoverScopeSelector ? document.querySelector(opts.hoverScopeSelector) : null) || document;
          const tipEls = Array.from(
            scope.querySelectorAll("[mattooltip], button[aria-label]")
          ).slice(0, 6);
          await withLViewMapCapture(async () => {
            await hoverProbe(tipEls, 80);
          });
        }
        scanResolvedTree();
      }
      if ((!pmViewFound2 || !promptState2) && runtimeState.ngLViewMap instanceof Map) {
        for (const lv of runtimeState.ngLViewMap.values()) {
          if (lv[0] instanceof Node && !lv[0].isConnected) continue;
          if (opts.excludeSelector && lv[0] instanceof Element && lv[0].closest(opts.excludeSelector)) {
            continue;
          }
          extractFromLView(lv);
          if (pmViewFound2 && promptState2) break;
        }
      }
      return { richEditor: richEditor2, pmViewFound: pmViewFound2, promptState: promptState2 };
    }
    const { richEditor, pmViewFound, promptState } = await capturePromptControllers(tb);
    runtimeState.promptState = promptState || null;
    const readPromptEmpty = () => {
      if (typeof promptState?.prompt?.Ke === "function") {
        return Boolean(promptState.prompt.Ke());
      }
      if (typeof promptState?.prompt?.Le === "function") {
        return Boolean(promptState.prompt.Le());
      }
      return null;
    };
    const hasValidator = () => typeof promptState?.Ff?.isValid === "function" || typeof promptState?.lf?.isValid === "function";
    const isPromptValid = () => typeof promptState?.Ff?.isValid === "function" ? promptState.Ff.isValid() === true : typeof promptState?.lf?.isValid === "function" ? promptState.lf.isValid() === true : false;
    const applyPromptStateText = (content) => {
      const applyFn = typeof promptState?.Gp === "function" ? promptState.Gp : typeof promptState?.Wn === "function" ? promptState.Wn : null;
      if (!promptState || !applyFn) return false;
      const segments = [{ type: "text", content }];
      applyFn.call(promptState, { Oe: segments, Te: segments });
      return true;
    };
    const isPromptPopulated = () => {
      const empty = readPromptEmpty();
      if (empty !== null) return empty === false;
      return hasValidator() ? isPromptValid() : false;
    };
    const isSynced = () => opts.strictSync && (readPromptEmpty() !== null || hasValidator()) ? isPromptPopulated() : true;
    const activePmTarget = pmViewFound || richEditor?.Tb || richEditor?.th;
    if (opts.strictSync) {
      if (activePmTarget) {
        applyToPmView(activePmTarget, text);
        await delay(120);
        if (hasWritten() && isSynced()) {
          return { ok: true, tier: "closure_pm" };
        }
      }
    } else if (activePmTarget || promptState) {
      applyToPmView(activePmTarget, text);
      await delay(100);
      if (promptState && (typeof promptState.Gp === "function" || typeof promptState.Wn === "function") && !isPromptPopulated()) {
        try {
          applyPromptStateText(text);
        } catch {
        }
        await delay(80);
      }
      if (hasWritten() || isPromptPopulated() || isPromptValid()) {
        return { ok: true, tier: "closure_pm" };
      }
    }
    function findEditorView() {
      const roots = [tb, tb.firstChild, tb.parentElement].filter(Boolean);
      for (const root of roots) {
        if (isPmViewStruct(root)) return root;
        let keys = [];
        try {
          keys = Object.getOwnPropertyNames(root);
        } catch {
          continue;
        }
        for (const k of keys) {
          if (k.startsWith("__ng") || k.startsWith("__zone")) continue;
          const val = readOwn(root, k);
          if (isPmViewStruct(val)) return val;
          if (val && typeof val === "object" && !(val instanceof Node) && val !== window) {
            let subKeys = [];
            try {
              subKeys = Object.getOwnPropertyNames(val);
            } catch {
              continue;
            }
            for (const sk of subKeys) {
              if (sk.startsWith("__ng") || sk.startsWith("__zone")) continue;
              const sub = readOwn(val, sk);
              if (isPmViewStruct(sub)) return sub;
            }
          }
        }
      }
      return null;
    }
    const view = findEditorView();
    if (view && applyToPmView(view, text)) {
      await delay(120);
      if (hasWritten() && isSynced()) return { ok: true, tier: "editor_view" };
    }
    try {
      tb.focus();
      const p2 = tb.querySelector("p");
      if (p2) p2.textContent = "";
      else {
        const paragraph = document.createElement("p");
        paragraph.append(document.createElement("br"));
        tb.replaceChildren(paragraph);
      }
      await delay(40);
      const pasteEv = new ClipboardEvent("paste", {
        bubbles: true,
        cancelable: true
      });
      Object.defineProperty(pasteEv, "clipboardData", {
        value: {
          getData: (t) => t === "text/plain" ? text : "",
          types: ["text/plain"],
          files: [],
          items: []
        }
      });
      tb.dispatchEvent(pasteEv);
      await delay(120);
      if (hasWritten() && isSynced()) return { ok: true, tier: "paste" };
    } catch {
    }
    try {
      const sel = window.getSelection();
      if (sel) {
        const range = document.createRange();
        range.selectNodeContents(tb);
        sel.removeAllRanges();
        sel.addRange(range);
        document.execCommand("delete", false);
      } else {
        document.execCommand("selectAll", false);
      }
      if (document.execCommand("insertText", false, text)) {
        await delay(100);
        if (hasWritten() && isSynced()) {
          return { ok: true, tier: "exec_command" };
        }
      }
    } catch {
    }
    if (opts.strictSync && promptState && (typeof promptState.Gp === "function" || typeof promptState.Wn === "function") && !isPromptPopulated()) {
      try {
        applyPromptStateText(text);
        await delay(120);
        if (isPromptPopulated()) {
          return { ok: true, tier: "prompt_state" };
        }
      } catch {
      }
    }
    try {
      tb.focus();
      const sel = window.getSelection();
      if (sel) {
        const range = document.createRange();
        range.selectNodeContents(tb);
        sel.removeAllRanges();
        sel.addRange(range);
      }
      tb.dispatchEvent(
        new InputEvent("beforeinput", {
          bubbles: true,
          cancelable: true,
          inputType: "deleteContentBackward"
        })
      );
      tb.dispatchEvent(
        new InputEvent("beforeinput", {
          bubbles: true,
          cancelable: true,
          inputType: "insertText",
          data: text
        })
      );
      await delay(120);
      if (hasWritten()) return { ok: true, tier: "beforeinput" };
    } catch {
    }
    const p = tb.querySelector("p") ?? document.createElement("p");
    p.textContent = text;
    if (!p.parentElement) tb.replaceChildren(p);
    tb.dispatchEvent(
      new InputEvent("input", {
        bubbles: true,
        composed: true,
        inputType: "insertText",
        data: text
      })
    );
    await delay(220);
    return { ok: hasWritten(), tier: "dom_p" };
  }

  // ts/attach_ingredients.ts
  function itemMatchesTarget(item, target) {
    const ids = ["id", "workflowId", "entityId", "mediaId", "primaryMediaId", "Oc", "vc"].map((field2) => readOwn(item, field2)).map((value) => cleanMediaId(typeof value === "number" ? String(value) : value)).filter(Boolean);
    const primary = target.primaryMediaId == null ? "" : cleanMediaId(String(target.primaryMediaId));
    if (ids.includes(cleanMediaId(target.id)) || primary && ids.includes(primary)) return true;
    const name = readOwn(item, "displayName");
    return Boolean(target.character && !target.tile && target.hasDisplayName && typeof name === "string" && name.trim().toLowerCase() === target.name.toLowerCase());
  }
  function itemNotReady(item) {
    const invalid = /^(?:INVALID|ERROR|FAILED|PENDING|LOADING)(?:_|$)|_NOT_SUPPORTED$/i;
    return readOwn(item, "isLoading") === true || ["Rp", "tl", "Gq"].some((field2) => {
      const state = readOwn(item, field2);
      return typeof state === "string" && invalid.test(state);
    });
  }
  function framesReady(items, targets) {
    if (!items || items.length !== targets.length) return false;
    const hasSlots = items.some((item) => readOwn(item, "Ud") != null || readOwn(item, "Xd") === "FIRST_FRAME");
    return targets.every((target, index) => {
      const slot = index === 0 ? "FIRST_FRAME" : "LAST_FRAME";
      const item = hasSlots ? items.find((entry) => readOwn(entry, "Ud") === slot || readOwn(entry, "Xd") === slot) : items[index];
      return !itemNotReady(item) && itemMatchesTarget(item, target);
    });
  }
  async function attachIngredients(cfg) {
    const onEditPage = /\/edit\//.test(location.pathname || "");
    const ingredientTargets = [];
    const tileMap2 = runtimeState.store?.getTileMap?.();
    if (Array.isArray(cfg.asset_ids)) {
      for (const id of cfg.asset_ids) {
        const t = tileMap2?.get(String(id));
        const hasDisplayName = Boolean(t?.displayName && String(t.displayName).trim());
        ingredientTargets.push({
          id: String(id),
          primaryMediaId: t?.primaryMediaId || t?.Fb?.id || t?.Fb?.mediaId || null,
          hasDisplayName,
          name: hasDisplayName && t?.displayName ? String(t.displayName).trim() : String(id),
          url: pickTileUrl(t),
          tile: t || null
        });
      }
    }
    if (Array.isArray(cfg.characters)) {
      for (const c of cfg.characters) {
        const key = String(c);
        let matched = tileMap2?.get(key) || null;
        if (!matched && tileMap2 instanceof Map) {
          const low = key.toLowerCase();
          for (const t of tileMap2.values()) {
            if (String(t?.type || "").toUpperCase() !== "CHARACTER") continue;
            const nm = String(t?.displayName || "").toLowerCase();
            if (nm === low || nm.includes(low)) {
              matched = t;
              break;
            }
          }
        }
        let charUrl = pickTileUrl(matched);
        let charPrimaryMediaId = matched?.primaryMediaId || matched?.Fb?.id || matched?.Fb?.mediaId || null;
        const looks = characterLooksOf(matched);
        if (looks) {
          for (const entry of looks.values()) {
            if (!entry) continue;
            if (!charPrimaryMediaId && entry.primaryMediaId) {
              charPrimaryMediaId = entry.primaryMediaId;
            }
            if (!charUrl) {
              charUrl = entry.Wb || entry.fifeUrl || entry.imageUrl || entry.url || entry.media?.Wb || entry.media?.fifeUrl || entry.media?.url || null;
            }
            if (!charUrl && Array.isArray(entry.history)) {
              for (const h of entry.history) {
                const candidateUrl = h?.Wb || h?.fifeUrl || h?.imageUrl || h?.url || h?.media?.Wb || h?.media?.fifeUrl || h?.media?.url || null;
                if (candidateUrl) {
                  charUrl = candidateUrl;
                  break;
                }
              }
            }
            if (charUrl && charPrimaryMediaId) break;
          }
        }
        const hasDisplayName = Boolean(
          matched?.displayName ? String(matched.displayName).trim() : key.trim()
        );
        ingredientTargets.push({
          id: matched?.id ? String(matched.id) : key,
          primaryMediaId: charPrimaryMediaId,
          hasDisplayName,
          name: matched?.displayName ? String(matched.displayName).trim() : key,
          url: charUrl,
          tile: matched || null,
          character: true
        });
      }
    }
    const initialTb = onEditPage ? await ensureEditComposer() : await ensureManualComposer();
    if (!onEditPage && !initialTb) return { ok: false, error: "manual_prompt_not_ready" };
    if (ingredientTargets.length > 0 && !onEditPage) {
      for (let pass = 0; pass < 4; pass += 1) {
        const staleRemoveBtns = Array.from(
          document.querySelectorAll(
            'flow-prompt-box flow-image-ingredient-chip button, flow-prompt-box button[aria-label*="Remove" i], flow-prompt-box [class*="chip"] button'
          )
        ).filter((el) => {
          if (!isVisibleEnabled(el)) return false;
          if (el.closest("flow-image-ingredient-chip")) return true;
          const lbl = (el.getAttribute("aria-label") || elText(el)).trim();
          return /^remove\b|remove ingredient|remove reference|remove frame/i.test(
            lbl
          );
        });
        if (staleRemoveBtns.length === 0) break;
        for (const btn of staleRemoveBtns) {
          btn.click();
        }
        await delay(100);
      }
    }
    const scope = (() => {
      let cur = initialTb?.parentElement;
      for (let i = 0; i < 6 && cur; i++) {
        if (cur.querySelector('button[disabled], button:not([disabled]), [role="tab"]') && cur.getBoundingClientRect().height >= 80) {
          return cur;
        }
        cur = cur.parentElement;
      }
      return document;
    })();
    const readPageItems = (page, ux) => {
      const raw = page?.Oa?.qc?.all?.() ?? ux?.Oa?.qc?.all?.() ?? page?.Oa?.oc?.all?.() ?? ux?.Oa?.oc?.all?.() ?? page?.Oa?.rc?.all?.() ?? ux?.Oa?.rc?.all?.() ?? page?.Qa?.oc?.all?.() ?? page?.Qa?.kc?.all?.() ?? page?.oc?.all?.() ?? ux?.Qa?.oc?.all?.() ?? ux?.Qa?.kc?.all?.();
      return Array.isArray(raw) ? raw : null;
    };
    if (ingredientTargets.length > 0 && !onEditPage && !(runtimeState.ngLViewMap instanceof Map)) {
      const tipEls = Array.from(
        document.querySelectorAll("[mattooltip], button[aria-label]")
      ).slice(0, 8);
      await withLViewMapCapture(async () => {
        await hoverProbe(tipEls, 50);
      });
    }
    const promptBoxEl = !onEditPage ? document.querySelector("flow-prompt-box") : null;
    const ingSearchRoots = [
      ...promptBoxEl ? [promptBoxEl] : [],
      ...scope && scope !== document && scope !== promptBoxEl ? [scope] : [],
      document
    ];
    const initialPage = !onEditPage ? findProjectPageInstance() : null;
    const initialUx = !onEditPage ? findLiveBasePromptBox(false, findPromptBoxHost(initialPage)) : null;
    const initialQaMode = String(
      initialPage?.Oa?.config?.mode?.() || initialPage?.Qa?.config?.mode?.() || initialUx?.Qa?.config?.mode?.() || ""
    );
    const hasAddIngredientsBtn = ingSearchRoots.some(
      (root) => Array.from(root.querySelectorAll('button, [role="button"]')).some(
        (el) => isVisibleEnabled(el) && /add ingredients to the prompt box|\bingredients\b/i.test(
          (el.getAttribute("aria-label") || elText(el) || el.getAttribute("title") || "").trim()
        )
      )
    );
    const hasFrameSlotBtn = ingSearchRoots.some(
      (root) => Array.from(root.querySelectorAll('button, [role="button"]')).some(
        (el) => isVisibleEnabled(el) && /^(?:start|end)$/i.test(
          (el.getAttribute("aria-label") || elText(el)).trim()
        )
      )
    );
    const isVideoFrames = !onEditPage && (initialQaMode ? initialQaMode === "VIDEO_FRAMES" : /^frames?$/i.test(String(cfg.video_type || "").trim()) && String(cfg.mode || "video").toLowerCase() === "video" || !hasAddIngredientsBtn && hasFrameSlotBtn);
    if (isVideoFrames && ingredientTargets.length > 2) {
      return { ok: false, error: "ingredient_attach_failed" };
    }
    let attachedSteps = 0;
    for (let idx = 0; idx < ingredientTargets.length; idx += 1) {
      const target = ingredientTargets[idx];
      if (!onEditPage && target.tile && (!isVideoFrames || !hasFrameSlotBtn)) {
        const projPage = findProjectPageInstance();
        if (projPage && typeof projPage.Ph === "function") {
          const beforeItems = readPageItems(projPage) || [];
          const prevCount = beforeItems.length;
          try {
            projPage.Ph(target.tile);
            await delay(180);
          } catch {
          }
          const afterItems = readPageItems(projPage) || [];
          const added = afterItems.some((item) => itemMatchesTarget(item, target)) || !isVideoFrames && afterItems.length > prevCount;
          if (added) {
            attachedSteps += 1;
            continue;
          }
        }
      }
      const slotPattern = isVideoFrames ? idx === 0 ? /^start$/i : /^end$/i : /add ingredients to the prompt box|\bingredients\b|\badd frame\b/i;
      let ingBtn = null;
      for (const root of ingSearchRoots) {
        ingBtn = Array.from(root.querySelectorAll('button, [role="button"]')).find(
          (el) => {
            if (!isVisibleEnabled(el)) return false;
            const label = (el.getAttribute("aria-label") || elText(el) || el.getAttribute("title") || "").trim();
            return slotPattern.test(label);
          }
        ) || null;
        if (ingBtn) break;
      }
      if (!ingBtn && isVideoFrames) {
        for (const root of ingSearchRoots) {
          ingBtn = Array.from(root.querySelectorAll('button, [role="button"]')).find(
            (el) => {
              if (!isVisibleEnabled(el)) return false;
              const label = (el.getAttribute("aria-label") || elText(el) || el.getAttribute("title") || "").trim();
              return /\badd frame\b/i.test(label);
            }
          ) || null;
          if (ingBtn) break;
        }
      }
      if (!ingBtn) break;
      const activeIngBtn = ingBtn;
      if (!(runtimeState.ngLViewMap instanceof Map)) {
        await withLViewMapCapture(async () => {
          activeIngBtn.click();
          await delay(250);
        });
      } else {
        activeIngBtn.click();
        await delay(250);
      }
      const searchInput = document.querySelector(
        'input[aria-label="Search assets"], input[placeholder*="Search" i]'
      );
      if ((searchInput instanceof HTMLInputElement || searchInput instanceof HTMLTextAreaElement) && isVisibleEnabled(searchInput)) {
        if (target.hasDisplayName) {
          searchInput.focus();
          setNativeValue(searchInput, target.name);
          await delay(250);
        } else if (searchInput.value) {
          setNativeValue(searchInput, "");
          await delay(250);
        }
      }
      const overlay = document.querySelector(
        'flow-media-picker-dialog, [role="dialog"], .cdk-overlay-pane, [role="listbox"], .mat-mdc-menu-panel'
      ) || document;
      const lowName = target.hasDisplayName ? target.name.toLowerCase() : "";
      const matchTarget = {
        id: target.id,
        primaryMediaId: target.primaryMediaId,
        lowName,
        url: target.url,
        fife: fifeBase(target.url)
      };
      let attached = false;
      const popEl = overlay.querySelector("flow-add-menu-popover-content") || document.querySelector("flow-add-menu-popover-content");
      if (popEl) {
        const findPopInst = (lv) => {
          if (!Array.isArray(lv)) return null;
          for (const cand of lv) {
            if (cand && typeof cand === "object" && !(cand instanceof Node) && (typeof cand.Qda === "function" || typeof cand.r9 === "function" || typeof cand.Hi === "function")) {
              return cand;
            }
          }
          return null;
        };
        let popInst = null;
        let p = resolveLView(popEl);
        for (let d = 0; d < 4 && Array.isArray(p); d++) {
          popInst = findPopInst(p);
          if (popInst) break;
          p = Array.isArray(p[3]) ? p[3] : Array.isArray(p[15]) ? p[15] : null;
        }
        if (!popInst && runtimeState.ngLViewMap instanceof Map) {
          for (const lv of runtimeState.ngLViewMap.values()) {
            if (!isLiveLView(lv)) continue;
            popInst = findPopInst(lv);
            if (popInst) break;
          }
        }
        if (popInst) {
          for (let w = 0; w < 15; w += 1) {
            if (typeof popInst.isPending === "function" && popInst.isPending()) {
              await delay(100);
            } else {
              break;
            }
          }
          const pool = (typeof popInst.ka === "function" ? popInst.ka() : null) || (typeof popInst.Hi === "function" ? popInst.Hi() : null) || [];
          const m = Array.isArray(pool) ? pool.find((a) => pickerAssetMatches(a, matchTarget)) || (lowName ? pool.find(
            (a) => String(
              readOwn(a, "title") || readOwn(a, "displayName") || ""
            ).toLowerCase().includes(lowName)
          ) : null) : null;
          if (m) {
            if (typeof popInst.Qda === "function") {
              popInst.Qda(m);
              attached = true;
            } else if (typeof popInst.r9 === "function") {
              popInst.r9(m);
              attached = true;
            } else if (typeof popInst.Hi === "function") {
              popInst.Hi(m);
              attached = true;
            }
            if (attached) await delay(180);
          }
        }
      }
      if (!attached) {
        const items = Array.from(
          overlay.querySelectorAll(
            '[role="option"], [role="menuitem"], .asset-tile, [data-testid*="asset"], [data-testid*="tile"], button, [role="button"]'
          )
        );
        const hit = items.find((el) => {
          if (!isVisibleEnabled(el) || el === searchInput) return false;
          const lbl = (el.getAttribute("aria-label") || elText(el)).trim();
          if (/^(?:close|cancel|search|clear|confirm|done)$/i.test(lbl)) {
            return false;
          }
          return pickerElementMatches(el, matchTarget);
        });
        if (hit) {
          hit.click();
          await delay(150);
          if (document.querySelector("flow-add-menu-popover-content")) {
            const detailAdd = document.querySelector(
              "flow-add-menu-detail-pane button.detail-add-to-prompt-btn"
            );
            if (isVisibleEnabled(detailAdd)) {
              detailAdd.click();
            } else if (hit.isConnected) {
              hit.click();
            }
          }
          attached = true;
        }
      }
      if (attached) {
        attachedSteps += 1;
        await delay(220);
        const confirmBtn = Array.from(
          overlay.querySelectorAll('button, [role="button"]')
        ).find((b) => {
          if (!isVisibleEnabled(b)) return false;
          const lbl = (b.getAttribute("aria-label") || elText(b)).trim();
          return /^(?:confirm|add media|add to prompt|add|done)$/i.test(lbl);
        });
        if (confirmBtn) {
          confirmBtn.click();
          await delay(220);
        }
      }
      if (document.querySelector(
        'flow-media-picker-dialog, flow-add-menu-popover-content, input[aria-label="Search assets"]'
      )) {
        document.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "Escape",
            code: "Escape",
            keyCode: 27,
            which: 27,
            bubbles: true,
            cancelable: true
          })
        );
        await delay(120);
        if (document.querySelector(
          'flow-media-picker-dialog, flow-add-menu-popover-content, input[aria-label="Search assets"]'
        )) {
          const backdrop = document.querySelector(".cdk-overlay-backdrop");
          if (backdrop instanceof HTMLElement) {
            backdrop.click();
            await delay(150);
          }
        }
      }
      if (isVideoFrames && !attached) break;
    }
    if (ingredientTargets.length > 0) {
      const projPage = !onEditPage ? findProjectPageInstance() : null;
      const liveUx = !onEditPage ? findLiveBasePromptBox(false, findPromptBoxHost(projPage)) : null;
      let finalItems = !onEditPage ? readPageItems(projPage, liveUx) : null;
      const ready = () => isVideoFrames ? framesReady(finalItems, ingredientTargets) : finalItems === null || finalItems.length >= ingredientTargets.length && !finalItems.some(itemNotReady);
      for (let attempt = 0; attachedSteps === ingredientTargets.length && !ready() && attempt < 25; attempt++) {
        await delay(100);
        finalItems = readPageItems(projPage, liveUx);
      }
      if (attachedSteps < ingredientTargets.length || !ready()) {
        return { ok: false, error: "ingredient_attach_failed" };
      }
    }
    const tb = findTextbox(onEditPage);
    if (!tb) return { ok: false, error: "prompt_textbox_not_found" };
    const promptHost = !onEditPage ? findPromptBoxHost(findProjectPageInstance()) : null;
    const composerSeeds = onEditPage ? [
      document.querySelector("flow-edit-video-prompt-box"),
      document.querySelector("flow-editor-page flow-rich-text-editor"),
      document.querySelector("flow-scene-builder flow-rich-text-editor"),
      document.querySelector("flow-rich-text-editor")
    ] : [
      document.querySelector(
        "flow-prompt-box flow-base-prompt-box flow-rich-text-editor"
      ),
      document.querySelector("flow-prompt-box flow-base-prompt-box"),
      document.querySelector("flow-prompt-box flow-rich-text-editor")
    ];
    const writeInfo = await writePromptBox(tb, cfg.prompt, {
      liveUx: findLiveBasePromptBox(onEditPage, promptHost),
      seeds: composerSeeds,
      excludeSelector: !onEditPage ? "flow-agent-panel, .agent-panel-wrapper, flow-creative-agent-prompt-box" : null,
      strictSync: true,
      onCloseSettings: closeSettingsAndMenus
    });
    if (tb instanceof HTMLTextAreaElement && !writeInfo.ok) {
      return { ok: false, error: "prompt_value_mismatch" };
    }
    const finalHost = !onEditPage ? findPromptBoxHost(findProjectPageInstance()) : null;
    const finalUx = findLiveBasePromptBox(onEditPage, finalHost);
    const tbLen = (tb instanceof HTMLTextAreaElement || tb instanceof HTMLInputElement ? tb.value : tb.textContent) || "";
    return {
      ok: true,
      composer: tb.closest(
        "flow-edit-video-prompt-box, flow-creative-agent-prompt-box, flow-agent-panel, flow-base-prompt-box"
      )?.tagName?.toLowerCase() || null,
      prompt_tier: writeInfo.tier,
      prompt_len: tbLen.length,
      settings_open: Boolean(!onEditPage && settingsOpen()),
      sk_agent: typeof finalHost?.Nl === "function" ? Boolean(finalHost.Nl()) : typeof finalHost?.Sk === "function" ? Boolean(finalHost.Sk()) : null,
      qa_mode: finalUx?.Qa?.config?.mode?.() || null,
      prompt_empty: typeof finalUx?.Qa?.prompt?.Ke === "function" ? Boolean(finalUx.Qa.prompt.Ke()) : typeof finalUx?.Qa?.prompt?.Le === "function" ? Boolean(finalUx.Qa.prompt.Le()) : null,
      qf: typeof finalUx?.wf === "function" ? Boolean(finalUx.wf()) : typeof finalUx?.qf === "function" ? Boolean(finalUx.qf()) : null
    };
  }

  // ts/character_bio.ts
  function entityField(message, field2) {
    if (!Array.isArray(message)) return void 0;
    const sparse = message.at(-1);
    return Array.isArray(sparse) ? message[field2 - 1] : readOwn(sparse, String(field2)) ?? message[field2 - 1];
  }
  function characterInfoMessage(tile) {
    const format = snapshotFormat()?.character;
    const entity = readOwn(tile, format?.entity ?? "Rc");
    const serialize = readOwn(entity, "toJSON");
    if (typeof serialize !== "function") return null;
    try {
      const root = serialize.call(entity);
      const info = entityField(
        entityField(root, format?.entityInfoField ?? 4),
        format?.characterInfoField ?? 3
      );
      return Array.isArray(info) ? info : null;
    } catch {
      return null;
    }
  }
  function characterPersonalityNotes(tile) {
    const info = characterInfoMessage(tile);
    if (!info) return null;
    const notes = entityField(info, snapshotFormat()?.character.notesField ?? 3);
    if (notes == null) return "";
    return typeof notes === "string" ? notes : null;
  }
  function characterVoice(tile) {
    const info = characterInfoMessage(tile);
    if (!info) return null;
    const format = snapshotFormat()?.character;
    const refs = entityField(info, format?.audioReferencesField ?? 2);
    if (!Array.isArray(refs) || refs.length === 0) return null;
    const first = refs[0];
    const preset = entityField(first, format?.presetVoiceField ?? 2);
    if (typeof preset === "string" && preset) return preset;
    const custom = entityField(first, format?.customVoiceField ?? 1);
    return typeof custom === "string" && custom ? custom : null;
  }
  function editableCharacter(tile) {
    return Boolean(tile && tile.type === "CHARACTER" && !tile.isPending && !isTrashedTile(tile));
  }
  async function characterBioOp(projectId, session2, request) {
    const store = projectStore(projectId, session2);
    let tiles = store && readProjectStore(store);
    if (!store || !tiles) return { ok: false, error: "project_store_changed" };
    const support = characterBioCompatibility();
    if (!support.ok) return support;
    if (projectMutationPending) return { ok: false, error: "project_mutation_pending" };
    if (request.action === "check") return { ok: true };
    if (projectsToRefresh.has(projectId) || request.action === "set" && !tiles.has(request.id)) {
      tiles = await refreshAfterUnknown(store);
      if (!tiles) return { ok: false, error: "project_refresh_failed", project_id: projectId };
    }
    if (request.action === "list") {
      const characters = Array.from(
        tiles,
        ([id2, tile2]) => editableCharacter(tile2) ? { id: id2, name: tile2.displayName ?? "", kind: "character" } : null
      ).filter((tile2) => tile2 !== null);
      return { ok: true, characters };
    }
    if (request.action !== "set") return { ok: false, error: "unknown_character_bio_action" };
    const { id, bio } = request;
    const tile = tiles.get(id);
    if (!editableCharacter(tile)) return { ok: false, error: "character_not_found", id };
    if (characterPersonalityNotes(tile) === null) {
      return { ok: false, error: "character_bio_unreadable", id };
    }
    const { format } = support;
    const after = await mutateAndVerify(
      store,
      {
        type: "single_tile",
        [format.tileId]: id,
        [format.tileChange]: { type: "set_character_personality_notes", [format.notes]: bio }
      },
      (fresh) => {
        const character = fresh.get(id);
        return editableCharacter(character) && characterPersonalityNotes(character) === bio;
      }
    );
    return after ? { ok: true } : { ok: false, error: "outcome_unknown", stage: "set_character_bio", project_id: projectId, id };
  }

  // ts/resolve_video_url.ts
  function isSparseMap(val) {
    return val !== null && typeof val === "object" && !Array.isArray(val);
  }
  function isJspbMessage(val) {
    return Array.isArray(val) || isSparseMap(val);
  }
  function jspbField(msg, fieldNumber) {
    if (fieldNumber < 1) return void 0;
    if (isSparseMap(msg)) {
      return msg[String(fieldNumber)];
    }
    if (!Array.isArray(msg) || msg.length === 0) {
      return void 0;
    }
    const denseIdx = fieldNumber - 1;
    const lastIdx = msg.length - 1;
    const tail = msg[lastIdx];
    if (isSparseMap(tail)) {
      if (denseIdx < lastIdx && msg[denseIdx] != null) {
        return msg[denseIdx];
      }
      return tail[String(fieldNumber)];
    }
    return denseIdx <= lastIdx ? msg[denseIdx] : void 0;
  }
  async function resolveVideoUrl(primaryMediaId, timeoutMs, bypassCache) {
    const signal = timeoutMs == null ? void 0 : AbortSignal.timeout(timeoutMs);
    const cacheKey = primaryMediaId ? String(primaryMediaId) : "";
    const wiz = window.WIZ_global_data || {};
    const at = typeof wiz.SNlM0e === "string" ? wiz.SNlM0e : "";
    const sid = typeof wiz.FdrFJe === "string" ? wiz.FdrFJe : "";
    const bl = readBuildLabel() ?? "";
    if (!cacheKey || !at) {
      return { ok: false, error: "missing_wiz_or_media_id" };
    }
    const cachedInfo = bypassCache ? void 0 : runtimeState.mediaInfoCache.get(cacheKey);
    if (cachedInfo && typeof cachedInfo.url === "string" && /^https?:\/\//i.test(cachedInfo.url) && Array.isArray(cachedInfo.candidates) && cachedInfo.candidates.length > 0) {
      return {
        ok: true,
        url: cachedInfo.url,
        download_url: typeof cachedInfo.download_url === "string" && /^https?:\/\//i.test(cachedInfo.download_url) ? cachedInfo.download_url : cachedInfo.url,
        candidates: cachedInfo.candidates.slice(),
        ...cachedInfo.media_kind ? { media_kind: cachedInfo.media_kind } : {}
      };
    }
    const { fifeHost, authuser, isSignedCdnHost } = fifeEnv();
    const asDirectUrl = (rawUrl) => {
      if (typeof rawUrl !== "string") return null;
      const trimmed = rawUrl.trim();
      if (!/^https?:\/\//i.test(trimmed)) return null;
      try {
        return new URL(trimmed).toString();
      } catch {
        return null;
      }
    };
    const rewriteFifeUrl = (rawUrl, optionsSuffix, proxyActive) => {
      const direct = asDirectUrl(rawUrl);
      if (!direct) return null;
      try {
        const parsed = new URL(direct);
        if (isSignedCdnHost(parsed)) {
          return parsed.toString();
        }
        const host = parsed.hostname.toLowerCase();
        if (host.endsWith(".googleusercontent.com") || host.endsWith(".fife.usercontent.google.com") || host === fifeHost.toLowerCase()) {
          if (proxyActive) {
            parsed.hostname = fifeHost;
          }
          if (optionsSuffix !== null) {
            const basePath = parsed.pathname.replace(/=[^/]*$/, "");
            parsed.pathname = optionsSuffix ? `${basePath}=${optionsSuffix}` : basePath;
          }
          if (authuser && parsed.hostname.toLowerCase() === fifeHost.toLowerCase()) {
            parsed.searchParams.set("authuser", authuser);
          }
        }
        return parsed.toString();
      } catch {
        return null;
      }
    };
    const isSignedUrl = (rawUrl) => {
      try {
        return isSignedCdnHost(new URL(rawUrl));
      } catch {
        return false;
      }
    };
    const pushCandidate = (list, raw) => {
      const direct = asDirectUrl(raw);
      if (direct && !list.includes(direct)) {
        list.push(direct);
      }
    };
    const recordSigned = (state2, direct) => {
      pushCandidate(state2.signedCandidates, direct);
      state2.signedDownloadUrl ||= direct;
      state2.signedStreamUrl ||= direct;
    };
    const hasExtractedUrls = (state2) => state2.signedCandidates.length > 0 || state2.unsignedCandidates.length > 0;
    const extractBranchUrl = (branch) => asDirectUrl(branch) || asDirectUrl(jspbField(branch, 1)) || asDirectUrl(jspbField(jspbField(branch, 1), 1));
    const extractFromProto = (proto, state2) => {
      const video = jspbField(proto, 8);
      if (isJspbMessage(video)) {
        const v6 = jspbField(video, 6);
        const rawV6Case1 = jspbField(v6, 1);
        const v6Case1 = extractBranchUrl(rawV6Case1);
        const v6Case2 = extractBranchUrl(jspbField(v6, 2));
        const v6Case3 = extractBranchUrl(jspbField(v6, 3));
        const proxyActive = Boolean(
          rawV6Case1 != null && !v6Case2 && !v6Case3 && !(v6Case1 && isSignedUrl(v6Case1))
        );
        for (const okDirect of [v6Case2, v6Case3]) {
          if (!okDirect) continue;
          if (isSignedUrl(okDirect)) {
            recordSigned(state2, okDirect);
          } else {
            const mm22 = rewriteFifeUrl(okDirect, "mm,22,15", proxyActive);
            const mm18 = rewriteFifeUrl(okDirect, "mm,18,15", proxyActive);
            const dUrl = rewriteFifeUrl(okDirect, "d", proxyActive);
            pushCandidate(state2.unsignedCandidates, mm22);
            pushCandidate(state2.unsignedCandidates, mm18);
            pushCandidate(state2.unsignedCandidates, dUrl);
            state2.unsignedStreamUrl ||= mm22;
            state2.unsignedDownloadUrl ||= dUrl;
          }
        }
        const v1 = jspbField(video, 1);
        const v2 = jspbField(video, 2);
        const v5 = jspbField(video, 5);
        for (const raw of [
          jspbField(v1, 9),
          jspbField(v5, 3),
          jspbField(v1, 13),
          jspbField(v1, 12),
          jspbField(v5, 1),
          jspbField(v1, 6),
          jspbField(v2, 4),
          v6Case1
        ]) {
          const direct = asDirectUrl(raw);
          if (!direct) continue;
          if (isSignedUrl(direct)) {
            recordSigned(state2, direct);
          } else {
            const dUrl = rewriteFifeUrl(direct, "d", proxyActive);
            const mm22 = rewriteFifeUrl(direct, "mm,22,15", proxyActive);
            const mm18 = rewriteFifeUrl(direct, "mm,18,15", proxyActive);
            const dv = rewriteFifeUrl(direct, "dv", proxyActive);
            pushCandidate(state2.unsignedCandidates, dUrl);
            pushCandidate(state2.unsignedCandidates, mm22);
            pushCandidate(state2.unsignedCandidates, mm18);
            pushCandidate(state2.unsignedCandidates, dv);
            state2.unsignedDownloadUrl ||= dUrl;
            state2.unsignedStreamUrl ||= mm22;
          }
        }
        if (hasExtractedUrls(state2)) {
          state2.mediaKind ||= "video";
          return;
        }
      }
      const image = jspbField(proto, 7);
      if (isJspbMessage(image)) {
        const i6 = jspbField(image, 6);
        const rawI6Case1 = jspbField(i6, 1);
        const i6Case1 = extractBranchUrl(rawI6Case1);
        const i6Case2 = extractBranchUrl(jspbField(i6, 2));
        const i6Case3 = extractBranchUrl(jspbField(i6, 3));
        const proxyActive = Boolean(
          rawI6Case1 != null && !i6Case2 && !i6Case3 && !(i6Case1 && isSignedUrl(i6Case1))
        );
        for (const direct of [i6Case2, i6Case3]) {
          if (!direct) continue;
          if (isSignedUrl(direct)) {
            recordSigned(state2, direct);
          } else {
            pushCandidate(state2.unsignedCandidates, direct);
            state2.unsignedDownloadUrl ||= direct;
            state2.unsignedStreamUrl ||= direct;
          }
        }
        const i1 = jspbField(image, 1);
        const i2 = jspbField(image, 2);
        for (const rawFife of [
          jspbField(i1, 14),
          jspbField(i2, 4),
          i6Case1
        ]) {
          const direct = asDirectUrl(rawFife);
          if (!direct) continue;
          if (isSignedUrl(direct)) {
            recordSigned(state2, direct);
          } else {
            const dUrl = rewriteFifeUrl(direct, "d", proxyActive);
            const s0Url = rewriteFifeUrl(direct, "s0", proxyActive);
            const s1600Url = rewriteFifeUrl(direct, "s1600-rw", proxyActive);
            pushCandidate(state2.unsignedCandidates, dUrl);
            pushCandidate(state2.unsignedCandidates, s0Url);
            pushCandidate(state2.unsignedCandidates, s1600Url);
            state2.unsignedDownloadUrl ||= dUrl;
            state2.unsignedStreamUrl ||= s1600Url;
          }
        }
        if (hasExtractedUrls(state2)) {
          state2.mediaKind ||= "image";
          return;
        }
      }
      const audio = jspbField(proto, 11);
      if (isJspbMessage(audio)) {
        const a6 = jspbField(audio, 6);
        const rawA6Case1 = jspbField(a6, 1);
        const a6Case1 = extractBranchUrl(rawA6Case1);
        const a6Case2 = extractBranchUrl(jspbField(a6, 2));
        const a6Case3 = extractBranchUrl(jspbField(a6, 3));
        const proxyActive = Boolean(
          rawA6Case1 != null && !a6Case2 && !a6Case3 && !(a6Case1 && isSignedUrl(a6Case1))
        );
        const a1 = jspbField(audio, 1);
        const a2 = jspbField(audio, 2);
        const a5 = jspbField(audio, 5);
        for (const rawAudio of [
          a6Case2,
          a6Case3,
          extractBranchUrl(jspbField(a5, 2)),
          extractBranchUrl(jspbField(a5, 3)),
          jspbField(a1, 4),
          jspbField(a1, 6),
          jspbField(a1, 3),
          jspbField(a1, 5),
          jspbField(a1, 9),
          jspbField(a1, 12),
          jspbField(a1, 13),
          jspbField(a1, 14),
          jspbField(a1, 2),
          jspbField(a1, 1),
          jspbField(a2, 4),
          jspbField(a2, 3),
          jspbField(a2, 1),
          jspbField(a5, 1),
          extractBranchUrl(jspbField(audio, 4)),
          extractBranchUrl(jspbField(audio, 3)),
          extractBranchUrl(jspbField(audio, 2)),
          extractBranchUrl(jspbField(audio, 1)),
          a6Case1
        ]) {
          const direct = asDirectUrl(rawAudio);
          if (!direct) continue;
          if (isSignedUrl(direct)) {
            recordSigned(state2, direct);
          } else {
            const rewritten = proxyActive ? rewriteFifeUrl(direct, null, true) || direct : direct;
            pushCandidate(state2.unsignedCandidates, rewritten);
            if (rewritten !== direct) {
              pushCandidate(state2.unsignedCandidates, direct);
            }
            state2.unsignedDownloadUrl ||= rewritten;
            state2.unsignedStreamUrl ||= rewritten;
          }
        }
        if (hasExtractedUrls(state2)) {
          state2.mediaKind ||= "audio";
        }
      }
    };
    async function fetchAs29s(innerArgsArray, state2) {
      try {
        const reqPayload = JSON.stringify([
          [["as29s", JSON.stringify(innerArgsArray), null, "generic"]]
        ]);
        const params = new URLSearchParams({
          rpcids: "as29s",
          "source-path": location.pathname || "/",
          bl,
          "f.sid": sid,
          hl: "en",
          rt: "c"
        });
        const body = `f.req=${encodeURIComponent(reqPayload)}&at=${encodeURIComponent(at)}`;
        const resp = await fetch(
          `/_/AiSandboxAngularFrontend/data/batchexecute?${params.toString()}`,
          {
            method: "POST",
            credentials: "include",
            signal,
            headers: {
              "Content-Type": "application/x-www-form-urlencoded;charset=UTF-8"
            },
            body
          }
        );
        if (!resp.ok) {
          return `http_${resp.status}`;
        }
        const text = await resp.text();
        const lines = text.split(/\r?\n/);
        let matchedRpc = false;
        for (const line of lines) {
          if (!line.startsWith("[")) continue;
          let entries;
          try {
            entries = JSON.parse(line);
          } catch {
            continue;
          }
          if (!Array.isArray(entries)) continue;
          for (const entry of entries) {
            if (!Array.isArray(entry) || entry[0] !== "wrb.fr" || entry[1] !== "as29s" || typeof entry[2] !== "string") {
              continue;
            }
            matchedRpc = true;
            let proto;
            try {
              proto = JSON.parse(entry[2]);
            } catch {
              continue;
            }
            extractFromProto(proto, state2);
          }
        }
        return matchedRpc ? null : "no_video_url_in_proto";
      } catch (err) {
        return err instanceof Error ? err.message : String(err);
      }
    }
    const state = {
      signedStreamUrl: null,
      signedDownloadUrl: null,
      signedCandidates: [],
      unsignedStreamUrl: null,
      unsignedDownloadUrl: null,
      unsignedCandidates: [],
      mediaKind: null
    };
    let lastErr = await fetchAs29s([cacheKey, null, [1]], state);
    if (!signal?.aborted && state.signedCandidates.length === 0 && state.unsignedCandidates.length === 0) {
      const fallbackErr = await fetchAs29s([cacheKey], state);
      if (fallbackErr && !lastErr) {
        lastErr = fallbackErr;
      }
    }
    const candidates = [];
    for (const cand of state.signedCandidates) {
      pushCandidate(candidates, cand);
    }
    for (const cand of state.unsignedCandidates) {
      pushCandidate(candidates, cand);
    }
    if (candidates.length === 0) {
      return { ok: false, error: lastErr || "no_video_url_in_proto" };
    }
    const finalDl = state.signedDownloadUrl || state.signedCandidates[0] || state.unsignedDownloadUrl || candidates[0];
    const finalUrl = state.signedStreamUrl || state.signedDownloadUrl || state.signedCandidates[0] || state.unsignedStreamUrl || finalDl;
    runtimeState.mediaInfoCache.set(cacheKey, {
      url: finalUrl,
      download_url: finalDl,
      candidates: candidates.slice(),
      ...state.mediaKind ? { media_kind: state.mediaKind } : {}
    });
    return {
      ok: true,
      url: finalUrl,
      download_url: finalDl,
      candidates: candidates.slice(),
      ...state.mediaKind ? { media_kind: state.mediaKind } : {}
    };
  }

  // ts/voice_confirmation.ts
  function findComponent(host, matches) {
    const view = resolveLView(host);
    const local = view?.find(matches);
    if (local) return local;
    for (const candidate of runtimeState.ngLViewMap?.values() ?? []) {
      if (!isLiveLView(candidate) || candidate[0] !== host) continue;
      const component = candidate.find(matches);
      if (component) return component;
    }
  }
  function voiceId(component, field2) {
    const read = readOwn(component, field2);
    if (typeof read !== "function") return void 0;
    const value = read.call(component);
    return typeof value === "string" && value ? value.replace(/^voices\//i, "") : void 0;
  }
  function bindCustomVoiceReceipt(pane, format) {
    const preview = pane.querySelector("flow-voice-preview-pane");
    const picker = pane.querySelector("flow-add-menu-popover-content");
    if (!preview || !picker) return;
    const component = findComponent(
      preview,
      (value) => typeof readOwn(readOwn(value, format.previewSaved), "subscribe") === "function"
    );
    const menu = findComponent(
      picker,
      (value) => typeof readOwn(value, format.pickerSelection) === "function"
    );
    const output = readOwn(component, format.previewSaved);
    const subscribe = readOwn(output, "subscribe");
    const selected = readOwn(menu, format.pickerSelection);
    if (typeof subscribe !== "function" || typeof selected !== "function") return;
    let receipt;
    const subscription = subscribe.call(output, (value) => {
      receipt = value;
    });
    return {
      selected: () => {
        const media = readOwn(receipt, "mediaId");
        const workflow = readOwn(receipt, "workflowId");
        if (!media && !workflow) return;
        const asset = selected.call(menu);
        if (media && readOwn(asset, "mediaId") === media || workflow && readOwn(asset, "workflowId") === workflow) {
          const id = readOwn(asset, "id");
          if (typeof id === "string") return id;
        }
      },
      close: () => {
        const unsubscribe = readOwn(subscription, "unsubscribe");
        if (typeof unsubscribe === "function") unsubscribe.call(subscription);
      }
    };
  }
  function bindVoiceConfirmation(format) {
    const shell = document.querySelector("flow-character-edit-page");
    const formHost = shell?.querySelector("flow-character-form");
    const frontEnd = readOwn(window, "default_AiSandboxAngularFrontend");
    const editorType = readOwn(frontEnd, format.editor);
    if (!shell || !formHost || typeof editorType !== "function") return;
    const editor = findComponent(shell, (value) => value instanceof editorType);
    const form = findComponent(formHost, (value) => typeof readOwn(value, format.selectedVoice) === "function");
    const query = readOwn(editor, format.entityQuery);
    const fetch2 = readOwn(query, "refetch");
    if (!form || typeof fetch2 !== "function" || typeof readOwn(editor, format.savedVoice) !== "function") return;
    return async (expected) => {
      const selected = voiceId(form, format.selectedVoice);
      if (!selected || expected && selected !== expected.replace(/^voices\//i, "")) return false;
      const deadline = performance.now() + 7e3;
      while (performance.now() < deadline && shell.isConnected) {
        const remaining = deadline - performance.now();
        const result = await Promise.race([
          Promise.resolve(fetch2.call(query)).catch(() => null),
          delay(remaining).then(() => null)
        ]);
        if (readOwn(result, "status") === "success" && voiceId(editor, format.savedVoice) === selected) return true;
        await delay(250);
      }
      return false;
    };
  }

  // ts/character_extra.ts
  var VOICE_ICON_WORDS = /* @__PURE__ */ new Set(["voice_selection", "settings_2", "play_arrow", "favorite", "Favorited"]);
  var UUID_VOICE_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
  var PLACEHOLDER_SAMPLE_RE = /\/(?:voices\/)?samples\/([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})\.wav(?:[?#]|$)/i;
  var STATIC_SAMPLE_RE = /\/(?:voices\/)?samples\/([^/?#]+)\.wav(?:[?#]|$)/i;
  var DEFAULT_VOICE_PERFORMANCE = "Read naturally in the selected voice.";
  var VOICE_SAVE_TIMEOUT_MS = 1e5;
  var SLOT_CLEAR_TIMEOUT_MS = 2e4;
  function readStr(obj, key) {
    const val = readOwn(obj, key);
    return typeof val === "string" ? val.trim() : typeof val === "number" ? String(val) : "";
  }
  function parseVoiceMeta(raw, mapKey) {
    if (!raw || typeof raw !== "object") return null;
    const keyStr = typeof mapKey === "string" ? mapKey.trim() : "";
    const objId = readStr(raw, "id");
    const rawId = /^voices\//i.test(keyStr) && !/^voices\//i.test(objId) ? keyStr : objId || keyStr;
    const bareId = rawId.replace(/^voices\//i, "");
    const mediaId = readStr(raw, "mediaId") || readStr(raw, "primaryMediaId") || null;
    const workflowId = readStr(raw, "workflowId") || null;
    const name = readStr(raw, "title") || readStr(raw, "displayName") || readStr(raw, "name") || bareId;
    if (!name && !rawId) return null;
    const description = readStr(raw, "description") || null;
    const custom = readOwn(raw, "isCustom") === true || readOwn(raw, "custom") === true || UUID_VOICE_RE.test(bareId);
    const id = custom ? bareId || (mediaId ?? workflowId ?? name).replace(/^voices\//i, "") : /^voices\//i.test(rawId) ? rawId : `voices/${bareId || name}`;
    return { id, name: name || id, description, custom, mediaId, workflowId };
  }
  function readVoiceCatalog(pane) {
    const entries = [];
    const byObject = /* @__PURE__ */ new Map();
    const merge = (meta, raw) => {
      const existing = entries.find(
        (e) => e.id.replace(/^voices\//i, "").toLowerCase() === meta.id.replace(/^voices\//i, "").toLowerCase() || !e.custom && !meta.custom && e.name.toLowerCase() === meta.name.toLowerCase()
      );
      if (existing) {
        if (meta.custom) {
          existing.custom = true;
          existing.id = meta.id.replace(/^voices\//i, "");
        } else if (/^voices\//i.test(meta.id)) {
          existing.id = meta.id;
        }
        existing.description ??= meta.description;
        existing.mediaId ??= meta.mediaId;
        existing.workflowId ??= meta.workflowId;
        if (raw && typeof raw === "object") byObject.set(raw, existing);
        return;
      }
      entries.push(meta);
      if (raw && typeof raw === "object") byObject.set(raw, meta);
    };
    const formHost = document.querySelector("flow-character-form");
    const { voiceMap: voiceMapKey } = characterVoiceFormat();
    const form = formHost ? findComponent(formHost, (v) => typeof readOwn(v, voiceMapKey) === "function") : void 0;
    const mapFn = readOwn(form, voiceMapKey);
    const rawMap = typeof mapFn === "function" ? mapFn.call(form) : null;
    if (rawMap instanceof Map) {
      for (const [k, v] of rawMap.entries()) {
        const meta = parseVoiceMeta(v, k);
        if (meta) merge(meta, v);
      }
    }
    const pickerHost = pane.querySelector("flow-add-menu-popover-content") ?? pane;
    const { pickerAssets } = characterPreviewFormat();
    const menu = findComponent(pickerHost, (v) => typeof readOwn(v, pickerAssets) === "function");
    const listFn = readOwn(menu, pickerAssets);
    const rawList = typeof listFn === "function" ? listFn.call(menu) : null;
    if (Array.isArray(rawList)) {
      for (const item of rawList) {
        const meta = parseVoiceMeta(item);
        if (meta) merge(meta, item);
      }
    }
    return { entries, byObject };
  }
  function rowObjectMeta(el, byObject) {
    const itemEl = el.closest("flow-add-menu-asset-item") ?? el.querySelector("flow-add-menu-asset-item") ?? el;
    const views = [];
    for (const host of [itemEl, el]) {
      const direct = resolveLView(host);
      if (direct && !views.includes(direct)) views.push(direct);
      for (const cand of runtimeState.ngLViewMap?.values() ?? []) {
        if (isLiveLView(cand) && cand[0] === host && !views.includes(cand)) views.push(cand);
      }
    }
    for (const lv of views) {
      for (const slot of lv) {
        if (!slot || typeof slot !== "object" || slot instanceof Node) continue;
        const directHit = byObject.get(slot);
        if (directHit) return directHit;
        const assetProp = readOwn(slot, "asset");
        const inner = typeof assetProp === "function" ? assetProp.call(slot) : assetProp;
        if (inner && typeof inner === "object") {
          const innerHit = byObject.get(inner) ?? parseVoiceMeta(inner) ?? void 0;
          if (innerHit) return innerHit;
        }
      }
    }
    return void 0;
  }
  function isRowActive(el) {
    const item = el.closest("flow-add-menu-asset-item, [role='option']");
    return el.classList.contains("asset-item-active") || el.getAttribute("aria-selected") === "true" || Boolean(item?.classList.contains("asset-item-active")) || item?.getAttribute("aria-selected") === "true" || Boolean((item ?? el).querySelector('.asset-item-active, [aria-selected="true"]'));
  }
  function rowMatchesQuery(row, want) {
    const bareId = row.id.replace(/^voices\//i, "");
    return [row.name, `voices/${row.name}`, row.id, bareId, `voices/${bareId}`, row.mediaId, row.workflowId].some((v) => typeof v === "string" && v.trim().toLowerCase() === want);
  }
  function voicePane() {
    return Array.from(document.querySelectorAll(".cdk-overlay-pane, [role='dialog']")).find((p) => {
      if (p.querySelector("mat-tooltip-component, .mdc-tooltip, flow-media-picker-dialog")) return false;
      if (/select a voice/i.test(elText(p))) {
        return p.matches("[role='dialog']") || Boolean(p.querySelector(
          "[role='dialog'], button, [role='option'], [role='menuitem'], flow-voice-preview-pane, flow-add-menu-popover-content, flow-add-menu-asset-item, .asset-title, .voice-card-name"
        ));
      }
      return Boolean(
        p.querySelector("flow-voice-preview-pane, .voice-card-name") || !/add from project/i.test(elText(p)) && p.querySelector("flow-add-menu-asset-item")
      );
    }) || null;
  }
  function renderedRows(pane) {
    const { entries, byObject } = readVoiceCatalog(pane);
    const used = /* @__PURE__ */ new Set();
    const rows = [];
    for (const b of Array.from(pane.querySelectorAll("button"))) {
      const title = elText(b.querySelector(".asset-title"));
      const desc = elText(b.querySelector(".asset-description"));
      const text = b.innerText || "";
      if (!title && !/voice_selection/.test(text)) continue;
      const lines = text.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
      const words = lines.filter((l) => !VOICE_ICON_WORDS.has(l));
      const name = title || words[0] || "";
      if (!name) continue;
      const domDesc = title ? desc || null : words.slice(1).join(" ") || null;
      const domCustom = lines.includes("settings_2");
      const low = name.toLowerCase();
      const meta = rowObjectMeta(b, byObject) ?? entries.find((m) => !used.has(m) && m.name.toLowerCase() === low && m.custom === domCustom) ?? entries.find((m) => !used.has(m) && m.name.toLowerCase() === low) ?? entries.find((m) => m.name.toLowerCase() === low && m.custom === domCustom) ?? entries.find((m) => m.name.toLowerCase() === low);
      if (meta) used.add(meta);
      const custom = meta ? meta.custom || domCustom : domCustom;
      const rawMetaId = meta?.id || "";
      const id = custom ? (rawMetaId || name).replace(/^voices\//i, "") : /^voices\//i.test(rawMetaId) ? rawMetaId : `voices/${rawMetaId || name}`;
      rows.push({
        id,
        name: title || meta?.name || name,
        description: domDesc ?? meta?.description ?? null,
        custom,
        mediaId: meta?.mediaId ?? null,
        workflowId: meta?.workflowId ?? null,
        el: b
      });
    }
    return rows;
  }
  function listScroller(pane) {
    return Array.from(pane.querySelectorAll("*")).find(
      (e) => e.scrollHeight > e.clientHeight + 50 && (/voice_selection/.test(e.innerText || "") || Boolean(e.querySelector(".asset-title, flow-add-menu-asset-item")))
    ) || null;
  }
  async function openDialog() {
    const existing = voicePane();
    if (existing) {
      if (!(runtimeState.ngLViewMap instanceof Map)) {
        await withLViewMapCapture(
          () => hoverProbe([existing, ...Array.from(existing.querySelectorAll("button")).slice(0, 3)])
        );
      }
      return existing;
    }
    let btn = null;
    for (let i = 0; i < 40 && !btn; i++) {
      btn = document.querySelector(
        'flow-character-voice-button .voice-selector-empty-btn, flow-character-voice-button .voice-card-start-btn, flow-character-voice-button button:not([aria-label="Play preview"])'
      ) ?? document.querySelector("flow-character-voice-button button");
      if (!btn) await delay(100);
    }
    if (!btn) return null;
    const trigger = btn;
    return withLViewMapCapture(async () => {
      trigger.click();
      for (let i = 0; i < 50; i++) {
        await delay(100);
        const pane = voicePane();
        if (pane && renderedRows(pane).length > 0) return pane;
      }
      return voicePane();
    });
  }
  async function collectAllRows(pane) {
    for (let i = 0; i < 25 && renderedRows(pane).length === 0; i++) await delay(300);
    const sc = listScroller(pane);
    const byKey = /* @__PURE__ */ new Map();
    const take = () => {
      for (const r of renderedRows(pane)) {
        const key = (r.id || r.name).toLowerCase();
        if (!byKey.has(key)) byKey.set(key, r);
      }
    };
    if (sc) sc.scrollTop = 0;
    await delay(250);
    take();
    for (let i = 0; sc && i < 60; i++) {
      const before = sc.scrollTop;
      sc.scrollTop = before + Math.max(120, sc.clientHeight - 60);
      await delay(200);
      take();
      if (sc.scrollTop === before) break;
    }
    return Array.from(byKey.values());
  }
  async function selectRow(pane, query) {
    const want = query.trim().toLowerCase();
    if (!want) return null;
    let sc = listScroller(pane);
    if (sc) sc.scrollTop = 0;
    await delay(200);
    for (let i = 0; i < 60; i++) {
      const curPane = voicePane() ?? pane;
      const rows = renderedRows(curPane);
      const row = rows.find((r) => rowMatchesQuery(r, want));
      if (row) {
        row.el.scrollIntoView({ block: "center" });
        if (!isRowActive(row.el)) {
          row.el.click();
          await delay(700);
        }
        return row;
      }
      if (!rows.length && i < 25) {
        await delay(300);
        continue;
      }
      sc ??= listScroller(curPane);
      if (!sc) break;
      const before = sc.scrollTop;
      sc.scrollTop = before + Math.max(120, sc.clientHeight - 60);
      await delay(200);
      if (sc.scrollTop === before) break;
    }
    return null;
  }
  function field(pane, test) {
    return Array.from(pane.querySelectorAll("textarea, input")).find((f) => test.test(f.getAttribute("placeholder") || "")) || null;
  }
  function paneButton(pane, re) {
    return Array.from(pane.querySelectorAll("button")).find((b) => isVisibleEnabled(b) && !/voice_selection/.test(b.innerText || "") && re.test(b.innerText || "")) || null;
  }
  async function saveCustomVoice(pane, { sample, performance: performance2, name, deadline }, format) {
    const sampleEl = field(pane, /hi there/i);
    const perfEl = field(pane, /performance style/i);
    if (!sampleEl || !perfEl) return { error: "voice_custom_fields_not_found" };
    if (sample) setNativeValue(sampleEl, sample);
    setNativeValue(perfEl, performance2 || DEFAULT_VOICE_PERFORMANCE);
    let nameEl = null;
    for (let i = 0; i < 30 && !nameEl; i++) {
      nameEl = field(voicePane() ?? pane, /voice name/i);
      if (!nameEl) await delay(100);
    }
    if (!nameEl) return { error: "voice_name_field_not_found" };
    if (name) setNativeValue(nameEl, name);
    const savedName = nameEl.value.trim();
    if (!savedName) return { error: "voice_name_required" };
    let save = null;
    for (let i = 0; i < 30 && !save; i++) {
      save = paneButton(voicePane() ?? pane, /save new voice/i);
      if (!save) await delay(100);
    }
    if (!save) return { error: "save_new_voice_button_not_found" };
    const saveError = /failed to save voice|preview generation failed|failed to load audio preview/i;
    const priorError = findSnackbarMatch(saveError);
    const oldRows = new Set(
      renderedRows(voicePane() ?? pane).filter((row) => row.custom && row.name === savedName).map((row) => row.el)
    );
    const receipt = format && bindCustomVoiceReceipt(voicePane() ?? pane, format);
    try {
      save.click();
      while (globalThis.performance.now() < deadline) {
        await delay(500);
        const error = findSnackbarMatch(saveError);
        if (error && (error.bar !== priorError?.bar || error.text !== priorError.text)) {
          const detail = error.text.match(saveError)?.[0];
          if (/^failed to save voice$/i.test(detail ?? "")) {
            return { error: "outcome_unknown", stage: "save_custom_voice", detail };
          }
          return { error: "custom_voice_preview_failed", stage: "generate_voice_preview", detail };
        }
        const current = voicePane();
        if (!current) {
          return {
            error: "outcome_unknown",
            stage: "save_custom_voice",
            detail: "Flow closes the voice dialog before it confirms the save"
          };
        }
        if (receipt) {
          const id = receipt.selected();
          if (id) return { name: savedName, id };
        } else {
          const saved = renderedRows(current).find((row) => row.custom && row.name === savedName && !oldRows.has(row.el));
          const saving = /\bsaving\b/i.test(elText(current.querySelector("button.voice-save-button")));
          if (saved && !saving) {
            if (!isRowActive(saved.el)) saved.el.click();
            return { name: savedName, id: saved.id };
          }
        }
      }
    } finally {
      receipt?.close();
    }
    return {
      error: "outcome_unknown",
      stage: "save_custom_voice",
      detail: "Flow does not confirm the custom voice before the time limit"
    };
  }
  function voiceButtonText() {
    const button = document.querySelector("flow-character-voice-button");
    const name = elText(button?.querySelector(".voice-card-name")).trim();
    return (name || elText(button)).replace(/\s+/g, " ").trim();
  }
  async function applyVoice(req) {
    const deadline = globalThis.performance.now() + VOICE_SAVE_TIMEOUT_MS;
    const base = String(req.voice || "").trim();
    const sample = String(req.sample || "").trim();
    const performance2 = String(req.performance || "").trim();
    const name = String(req.voice_name || "").trim();
    const custom = Boolean(sample || performance2);
    if (custom && sample.length > 120) return { ok: false, error: "voice_sample_over_120_characters" };
    const format = frontendBuild(readBuildLabel())?.voiceConfirmation;
    let pane = await openDialog();
    if (!pane) return { ok: false, error: "voice_dialog_not_available" };
    const confirm = format && bindVoiceConfirmation(format);
    if (format && !confirm) {
      await dismissOverlay();
      return { ok: false, error: "voice_confirmation_unavailable" };
    }
    let row = null;
    if (base) {
      row = await selectRow(pane, base);
      if (!row) {
        const available2 = (await collectAllRows(voicePane() ?? pane)).map((r) => r.name);
        await dismissOverlay();
        return { ok: false, error: `voice_not_found:${base}`, available_voices: available2 };
      }
    }
    let expected = row?.name ?? base;
    let expectedId = row?.id;
    if (custom) {
      const result = await saveCustomVoice(voicePane() ?? pane, { sample, performance: performance2, name, deadline }, format);
      if ("error" in result) {
        await dismissOverlay();
        return { ok: false, ...result };
      }
      expected = result.name;
      expectedId = result.id;
      await delay(250);
    }
    pane = voicePane() ?? pane;
    const add = paneButton(pane, /add to character/i);
    if (add) add.click();
    else clickButtonByRegex(/^(?:add to character|done|apply|select)$/i, pane);
    await delay(1500);
    if (voicePane()) await dismissOverlay();
    const shown = voiceButtonText();
    const expect = expected.toLowerCase();
    if (expect && !shown.toLowerCase().includes(expect)) {
      return { ok: false, error: "voice_not_applied", shown };
    }
    if (confirm && !await confirm(expectedId)) {
      return { ok: false, error: "outcome_unknown", stage: "set_character_voice" };
    }
    return { ok: true, applied: [custom ? "custom_voice" : "voice"], shown };
  }
  function isPlaceholderVoiceSampleUrl(url) {
    return PLACEHOLDER_SAMPLE_RE.test(url);
  }
  async function audioResult(src, fallbacks = []) {
    for (const a of Array.from(document.querySelectorAll("audio"))) a.pause();
    let lastStatus = 0;
    for (const url of new Set([src, ...fallbacks].filter(Boolean))) {
      const res = await fetch(url);
      if (!res.ok) {
        lastStatus = res.status;
        continue;
      }
      const bytes = new Uint8Array(await res.arrayBuffer());
      let bin = "";
      for (let i = 0; i < bytes.length; i += 32768) bin += String.fromCharCode(...bytes.subarray(i, i + 32768));
      return { ok: true, mime: res.headers.get("content-type") || "audio/wav", data: btoa(bin), voice: voiceButtonText() };
    }
    return { ok: false, error: `voice_preview_fetch_failed:${lastStatus}` };
  }
  function audioElementUrl(a) {
    const rawAttr = a.getAttribute("src")?.trim() || "";
    const url = (a.currentSrc || (rawAttr ? a.src : "")).trim();
    if (!/^(?:https?:|blob:)/i.test(url) || url === location.href || url === document.baseURI) return "";
    return isPlaceholderVoiceSampleUrl(url) ? "" : url;
  }
  function knownAudioUrls() {
    const fromEls = Array.from(document.querySelectorAll("audio")).map(audioElementUrl).filter(Boolean);
    const fromNet = performance.getEntriesByType("resource").filter((e) => e.initiatorType === "audio" || /flow-content\.google\/audio\/|\/(?:voices\/)?samples\/[^/?#]+\.wav/i.test(e.name)).map((e) => e.name);
    return [...fromEls, ...fromNet].filter(
      (s) => /^(?:https?:|blob:)/i.test(s) && s !== location.href && !isPlaceholderVoiceSampleUrl(s)
    );
  }
  function previewPaneAudioUrl(pane) {
    const activePane = voicePane() ?? pane;
    const scope = activePane.querySelector("flow-voice-preview-pane") ?? activePane;
    return Array.from(scope.querySelectorAll("audio")).map(audioElementUrl).find(Boolean) || "";
  }
  async function resolveCustomAudioCandidates(ids) {
    const seen = /* @__PURE__ */ new Set();
    for (const raw of ids) {
      const clean = typeof raw === "string" ? raw.trim().replace(/^voices\//i, "") : "";
      if (!clean || seen.has(clean)) continue;
      seen.add(clean);
      const r = await resolveVideoUrl(clean, 1e4);
      if (r.ok) return Array.from(new Set([r.download_url, r.url, ...r.candidates].filter(Boolean)));
    }
    return [];
  }
  async function resolveCharacterCustomVoiceUrls() {
    const formHost = document.querySelector("flow-character-form");
    if (formHost && !(runtimeState.ngLViewMap instanceof Map)) {
      await withLViewMapCapture(
        () => hoverProbe([formHost, ...Array.from(formHost.querySelectorAll("button")).slice(0, 3)])
      );
    }
    const directUrls = [];
    const candidates = [];
    const pushRecord = (obj) => {
      if (!obj || typeof obj !== "object") return;
      for (const k of ["audioUrl", "sampleUrl", "previewUrl", "fifeUrl", "url"]) {
        const u = readStr(obj, k);
        if (/^(?:https?:|blob:)/i.test(u) && !isPlaceholderVoiceSampleUrl(u)) directUrls.push(u);
      }
      candidates.push(readStr(obj, "mediaId"), readStr(obj, "primaryMediaId"), readStr(obj, "id"), readStr(obj, "workflowId"));
    };
    for (const a of Array.from(document.querySelectorAll("audio"))) {
      const m = PLACEHOLDER_SAMPLE_RE.exec(a.getAttribute("src") || a.currentSrc || "");
      if (m?.[1]) candidates.push(m[1]);
    }
    const fmt = characterVoiceFormat();
    const form = formHost ? findComponent(
      formHost,
      (v) => typeof readOwn(v, fmt.selectedVoice) === "function" || typeof readOwn(v, fmt.voiceMap) === "function"
    ) : void 0;
    const recFn = readOwn(form, fmt.selectedRecord);
    pushRecord(typeof recFn === "function" ? recFn.call(form) : void 0);
    const selFn = readOwn(form, fmt.selectedVoice);
    const selVal = typeof selFn === "function" ? selFn.call(form) : void 0;
    const selId = typeof selVal === "string" ? selVal.trim() : "";
    const mapFn = readOwn(form, fmt.voiceMap);
    const vMap = typeof mapFn === "function" ? mapFn.call(form) : null;
    if (selId && vMap instanceof Map) pushRecord(vMap.get(selId) ?? vMap.get(selId.replace(/^voices\//i, "")));
    if (selId && !/^voices\//i.test(selId)) candidates.push(selId);
    if (directUrls.length > 0) return directUrls;
    const routeChar = /\/character\/([^/?#]+)/.exec(location.pathname || "")?.[1];
    const tile = routeChar ? runtimeState.store?.getTileMap?.()?.get(routeChar) : void 0;
    const tileVoice = tile ? characterVoice(tile) : null;
    if (tileVoice && !/^voices\//i.test(tileVoice)) candidates.push(tileVoice);
    const direct = await resolveCustomAudioCandidates(candidates);
    if (direct.length > 0) return direct;
    if (!candidates.some((c) => typeof c === "string" && UUID_VOICE_RE.test(c.trim()))) return [];
    const pane = await openDialog();
    if (!pane) return [];
    const shown = voiceButtonText().toLowerCase();
    const rows = renderedRows(pane);
    const matched = rows.find((r) => isRowActive(r.el) && r.custom) ?? rows.find((r) => candidates.some((c) => Boolean(c && rowMatchesQuery(r, c.toLowerCase())))) ?? (shown ? rows.find((r) => r.name.toLowerCase() === shown) : void 0);
    const paneSrc = previewPaneAudioUrl(pane);
    await dismissOverlay();
    if (paneSrc && !STATIC_SAMPLE_RE.test(paneSrc)) return [paneSrc];
    return matched ? resolveCustomAudioCandidates([matched.mediaId, matched.id, matched.workflowId]) : [];
  }
  async function previewVoice() {
    let play = null;
    for (let i = 0; i < 40 && !play; i++) {
      play = document.querySelector("flow-character-voice-button")?.querySelector('button[aria-label="Play preview"]') ?? null;
      if (!play) await delay(500);
    }
    if (!play) return { ok: false, error: "voice_preview_button_not_found" };
    const before = new Set(knownAudioUrls());
    const readPageAudio = () => Array.from(document.querySelectorAll("flow-character-voice-button audio, audio")).map(audioElementUrl).find(Boolean) || knownAudioUrls().find((u) => !before.has(u)) || "";
    play.click();
    let src = "";
    let fallbacks = [];
    for (let i = 0; i < 120 && !src; i++) {
      await delay(500);
      src = readPageAudio();
      if (!src && (i === 5 || i === 15)) {
        if (isVisibleEnabled(play)) play.click();
        const resolved = await resolveCharacterCustomVoiceUrls();
        if (resolved.length > 0) [src, ...fallbacks] = resolved;
      }
    }
    if (!src) return { ok: false, error: "voice_preview_audio_not_found" };
    return audioResult(src, fallbacks);
  }
  function matchesPlainAuditionUrl(url, row, priorPaneSrc, switched) {
    if (!/^(?:https?:|blob:)/i.test(url) || isPlaceholderVoiceSampleUrl(url)) return false;
    if (switched && priorPaneSrc && url === priorPaneSrc) return false;
    const staticMatch = STATIC_SAMPLE_RE.exec(url);
    if (staticMatch) {
      const norm = (s) => s.toLowerCase().replace(/[-_\s]+/g, "_");
      return !row.custom && norm(staticMatch[1]) === norm(row.name);
    }
    return true;
  }
  async function auditionVoice(req) {
    const base = String(req.voice || "").trim();
    const sample = String(req.sample || "").trim();
    const performance2 = String(req.performance || "").trim();
    if (!base) return { ok: false, error: "audition_needs_voice" };
    if (sample.length > 120) return { ok: false, error: "voice_sample_over_120_characters" };
    const pane = await openDialog();
    if (!pane) return { ok: false, error: "voice_dialog_not_available" };
    const activeBefore = renderedRows(pane).find((r) => isRowActive(r.el));
    const priorPaneSrc = previewPaneAudioUrl(pane);
    const row = await selectRow(pane, base);
    if (!row) {
      await dismissOverlay();
      return { ok: false, error: `voice_not_found:${base}` };
    }
    const switched = Boolean(activeBefore && activeBefore.id !== row.id);
    const generated = Boolean(sample || performance2);
    let src = "";
    let fallbacks = [];
    if (!generated) {
      const initialPane = previewPaneAudioUrl(pane);
      if (matchesPlainAuditionUrl(initialPane, row, priorPaneSrc, switched)) {
        src = initialPane;
      } else {
        const before = new Set(knownAudioUrls());
        const curPane = voicePane() ?? pane;
        const play = curPane.querySelector('flow-voice-preview-pane button[aria-label*="Play" i]') ?? paneButton(curPane, /preview/i);
        if (isVisibleEnabled(play)) play.click();
        const sampleSuffix = `/samples/${row.name.toLowerCase()}.wav`;
        for (let i = 0; i < 16 && !src; i++) {
          await delay(250);
          const paneUrl = previewPaneAudioUrl(pane);
          if (matchesPlainAuditionUrl(paneUrl, row, priorPaneSrc, switched)) {
            src = paneUrl;
            break;
          }
          src = knownAudioUrls().find((u) => !before.has(u) && matchesPlainAuditionUrl(u, row, priorPaneSrc, switched)) || "";
          if (!src && !row.custom && i >= 2) {
            src = knownAudioUrls().find((u) => u.toLowerCase().includes(sampleSuffix)) || "";
          }
          if (!src && i === 6 && (row.mediaId || row.custom)) {
            const resolved = await resolveCustomAudioCandidates([row.mediaId, row.custom ? row.id : null, row.workflowId]);
            if (resolved.length > 0) [src, ...fallbacks] = resolved;
          }
        }
      }
    } else {
      const curPane = voicePane() ?? pane;
      const sampleEl = field(curPane, /hi there/i);
      const perfEl = field(curPane, /performance style/i);
      if (sample && sampleEl) setNativeValue(sampleEl, sample);
      if (performance2 && perfEl) setNativeValue(perfEl, performance2);
      await delay(300);
      let play = null;
      for (let i = 0; i < 30 && !play; i++) {
        play = paneButton(voicePane() ?? pane, /preview/i);
        if (!play) await delay(100);
      }
      if (!play) {
        await dismissOverlay();
        return { ok: false, error: "voice_preview_button_not_found" };
      }
      const genErrRe = /preview generation failed|failed to load audio preview/i;
      const priorErr = findSnackbarMatch(genErrRe);
      const beforePane = previewPaneAudioUrl(pane);
      const before = new Set(knownAudioUrls());
      play.click();
      for (let i = 0; i < 180 && !src; i++) {
        await delay(500);
        const err = findSnackbarMatch(genErrRe);
        if (err && (err.bar !== priorErr?.bar || err.text !== priorErr.text)) {
          await dismissOverlay();
          return { ok: false, error: "custom_voice_preview_failed", detail: err.text, voice: row.name };
        }
        const paneUrl = previewPaneAudioUrl(pane);
        if (paneUrl && paneUrl !== beforePane && !before.has(paneUrl) && !STATIC_SAMPLE_RE.test(paneUrl)) {
          src = paneUrl;
          break;
        }
        src = knownAudioUrls().find((u) => !before.has(u) && !STATIC_SAMPLE_RE.test(u)) || "";
      }
    }
    let result;
    try {
      result = src ? await audioResult(src, fallbacks) : { ok: false, error: "voice_audition_audio_not_found" };
    } catch (e) {
      result = { ok: false, error: `voice_audition_fetch_failed:${String(e)}`, url: src };
    }
    await dismissOverlay();
    return { ...result, voice: row.name };
  }
  function hasVisibleSoupyOverlay(root) {
    for (const ov of Array.from(root.querySelectorAll("flow-soupy-overlay"))) {
      const style = getComputedStyle(ov);
      if (style.display === "none" || style.visibility === "hidden") continue;
      if (ov.getClientRects().length > 0 || Array.from(ov.querySelectorAll("*")).some((c) => c.getClientRects().length > 0)) {
        return true;
      }
    }
    return false;
  }
  function isPreviewOverlayBusy(preview) {
    const root = preview.closest("flow-character-preview-panel") ?? preview;
    return root.matches('[aria-busy="true"]') || Boolean(root.querySelector('[aria-busy="true"]')) || hasVisibleSoupyOverlay(root);
  }
  function dispatchHoverEnter(el) {
    const r = el.getBoundingClientRect();
    const init = { clientX: r.left + Math.max(2, r.width / 2), clientY: r.top + Math.max(2, r.height / 2) };
    el.dispatchEvent(new PointerEvent("pointerenter", { ...init, bubbles: false }));
    el.dispatchEvent(new PointerEvent("pointermove", { ...init, bubbles: true }));
    el.dispatchEvent(new MouseEvent("mouseenter", { ...init, bubbles: false }));
    el.dispatchEvent(new MouseEvent("mouseover", { ...init, bubbles: true }));
  }
  async function clearPreviewSlot(slot = "portrait") {
    const deadline = globalThis.performance.now() + SLOT_CLEAR_TIMEOUT_MS;
    const labelRe = slot === "body" ? /\bbody\b/i : /\bportrait\b/i;
    let clickedChip;
    let missingBodyTicks = 0;
    let settledTicks = 0;
    while (globalThis.performance.now() < deadline) {
      const chipBtns = Array.from(
        document.querySelectorAll("flow-character-preview-panel flow-slot-chip-button button")
      ).filter((b) => b.getClientRects().length > 0);
      const slotBtn = chipBtns.find((b) => labelRe.test(elText(b)));
      if (slot === "body" && !slotBtn) {
        missingBodyTicks += 1;
        if (missingBodyTicks >= 20) return { ok: false, error: "character_body_slot_unavailable" };
        await delay(100);
        continue;
      }
      if (slotBtn && !slotBtn.classList.contains("chip-button-active")) {
        if (!isVisibleEnabled(slotBtn)) return { ok: false, error: `character_${slot}_slot_unavailable` };
        if (slotBtn !== clickedChip) {
          clickedChip = slotBtn;
          slotBtn.click();
        }
        await delay(200);
        continue;
      }
      const preview2 = document.querySelector("flow-character-image-preview");
      if (!preview2 || isPreviewOverlayBusy(preview2)) {
        settledTicks = 0;
        await delay(100);
        continue;
      }
      if (/add from project/i.test(elText(preview2))) return { ok: true, deleted: false, empty: true };
      const hasMediaDom = Boolean(
        preview2.querySelector('img.preview-image[src], .image-frame img[src], button[aria-label="Delete image"]')
      );
      settledTicks += 1;
      if (hasMediaDom || settledTicks >= 8) break;
      await delay(100);
    }
    const preview = document.querySelector("flow-character-image-preview");
    if (!preview) return { ok: false, error: `character_${slot}_slot_unavailable` };
    if (slot === "body") {
      const bodyActive = Array.from(
        document.querySelectorAll("flow-character-preview-panel flow-slot-chip-button button.chip-button-active")
      ).some((b) => /\bbody\b/i.test(elText(b)));
      if (!bodyActive) return { ok: false, error: "character_body_slot_unavailable" };
    }
    if (isPreviewOverlayBusy(preview)) return { ok: false, error: "character_preview_busy" };
    if (/add from project/i.test(elText(preview))) return { ok: true, deleted: false, empty: true };
    let del = null;
    for (let i = 0; i < 12; i++) {
      dispatchHoverEnter(preview.querySelector(".image-frame") ?? preview);
      await delay(120);
      const cand = preview.querySelector('button[aria-label="Delete image"]');
      if (isVisibleEnabled(cand)) {
        del = cand;
        break;
      }
      if (/add from project/i.test(elText(preview))) return { ok: true, deleted: false, empty: true };
    }
    if (!del) return { ok: false, error: "character_slot_not_deletable" };
    const isSlotCleared = () => {
      const cur = document.querySelector("flow-character-image-preview");
      return Boolean(cur && !isPreviewOverlayBusy(cur) && /add from project/i.test(elText(cur)));
    };
    del.click();
    for (let i = 0; i < 30; i++) {
      await delay(100);
      if (isSlotCleared()) return { ok: true, deleted: true, empty: true };
      const confirm = Array.from(document.querySelectorAll(".cdk-overlay-pane button, [role='dialog'] button")).find((b) => isVisibleEnabled(b) && /^delete$/i.test(elText(b).trim()));
      if (confirm) {
        confirm.click();
        break;
      }
    }
    for (let i = 0; i < 80; i++) {
      await delay(100);
      if (isSlotCleared()) return { ok: true, deleted: true, empty: true };
    }
    return { ok: false, error: "portrait_delete_not_confirmed" };
  }
  async function deletePortrait() {
    return clearPreviewSlot("portrait");
  }
  async function characterExtraOp(req) {
    const action = String(req?.action || "").toLowerCase();
    if (action === "apply_voice") return applyVoice(req);
    if (action === "preview_voice") return previewVoice();
    if (action === "audition_voice") return auditionVoice(req);
    if (action === "delete_portrait") return deletePortrait();
    if (action === "list_all_voices") {
      const pane = await openDialog();
      if (!pane) return { ok: false, error: "voice_dialog_not_available" };
      const rows = await collectAllRows(pane);
      await dismissOverlay();
      return {
        ok: true,
        voices: rows.map((r) => ({ id: r.id, name: r.name, description: r.description, custom: r.custom }))
      };
    }
    return { ok: false, error: `unknown_character_extra_op:${action}` };
  }

  // ts/character_media.ts
  var UPLOAD_SLOT_TIMEOUT_MS = 3e4;
  var NON_SLOT_CONTROL_SELECTOR = "flow-slot-chip-button, flow-character-form, flow-edit-character-footer, flow-character-prompt-box";
  function findPreviewSlotActionButton(re) {
    for (const root of document.querySelectorAll("flow-character-preview-panel, flow-character-image-preview")) {
      const hit = Array.from(root.querySelectorAll('button, flow-button, [role="button"]')).find(
        (el) => {
          if (el.closest(NON_SLOT_CONTROL_SELECTOR) || !isVisibleEnabled(el)) return false;
          const aria = (el.getAttribute("aria-label") || el.getAttribute("title") || "").trim();
          const raw = elText(el);
          const tail = raw.split(/\r?\n/).map((s) => s.trim()).filter(Boolean).pop() || "";
          return re.test(aria) || re.test(raw) || re.test(tail);
        }
      );
      if (hit) {
        const inner = hit.tagName === "FLOW-BUTTON" ? hit.querySelector("button") : null;
        return inner instanceof HTMLElement ? inner : hit;
      }
    }
    return null;
  }
  async function captureLViewAndClick(fn) {
    if (runtimeState.ngLViewMap instanceof Map) {
      fn();
      return;
    }
    await withLViewMapCapture(async () => {
      fn();
      await delay(250);
    });
  }
  function callPanel(panel, name) {
    const method2 = readOwn(panel, name);
    return typeof method2 === "function" ? method2.call(panel) : void 0;
  }
  function getCharacterPreviewInstance() {
    const format = characterPreviewFormat();
    const roots = document.querySelectorAll(
      "flow-character-preview-panel, flow-character-image-preview"
    );
    const seen = /* @__PURE__ */ new Set();
    for (const root of roots) {
      const startLv = resolveLView(root);
      if (!Array.isArray(startLv)) continue;
      const queue = [[startLv, 0]];
      while (queue.length > 0) {
        const next = queue.shift();
        if (!next) break;
        const [lv, depth] = next;
        if (!Array.isArray(lv) || seen.has(lv)) continue;
        seen.add(lv);
        for (const slot of lv) {
          const lc = readOwn(slot, format.lifecycle);
          if (slot && typeof slot === "object" && !(slot instanceof Node) && !Array.isArray(slot) && !(slot instanceof Map) && !(lc && typeof lc === "object" && readOwn(lc, format.destroyed)) && typeof readOwn(slot, format.upload) === "function" && typeof readOwn(slot, format.marker) === "function") {
            return {
              upload: () => callPanel(slot, format.upload),
              media: (which) => legacyMedia(callPanel(slot, format[which])),
              source: () => callPanel(slot, format.source),
              busy: () => callPanel(slot, format.busy)
            };
          }
        }
        if (depth < 4) {
          if (Array.isArray(lv[3])) queue.push([lv[3], depth + 1]);
          if (Array.isArray(lv[15])) queue.push([lv[15], depth + 1]);
        }
      }
    }
    return null;
  }
  function normSlot(raw) {
    return String(raw || "portrait").toLowerCase() === "body" ? "body" : "portrait";
  }
  function readPreviewSlotState(slot) {
    const previewComp = getCharacterPreviewInstance();
    const slotMedia = previewComp?.media(slot);
    const slotMediaId = String(slotMedia?.id || "").trim();
    const compSrc = String(previewComp?.source() || "").trim();
    const imgSrc = (document.querySelector("flow-character-image-preview img.preview-image[src]")?.getAttribute("src") || "").trim();
    const soupyBusy = Array.from(
      document.querySelectorAll("flow-character-preview-panel flow-soupy-overlay, flow-character-image-preview flow-soupy-overlay")
    ).some((ov) => {
      const st = getComputedStyle(ov);
      return st.display !== "none" && st.visibility !== "hidden" && ov.getClientRects().length > 0;
    });
    const isAreaBusy = soupyBusy || Boolean(
      document.querySelector(
        'flow-character-preview-panel [aria-busy="true"], flow-character-image-preview [aria-busy="true"]'
      )
    ) || Boolean(previewComp?.busy());
    return { previewComp, slotMedia, slotMediaId, compSrc, imgSrc, isAreaBusy };
  }
  function dismissAllSnackbars() {
    let dismissed = false;
    for (const snack of document.querySelectorAll(
      "flow-snackbar, simple-snack-bar, mat-snack-bar-container"
    )) {
      if (clickButtonByRegex(/^dismiss$/i, snack)) dismissed = true;
    }
    return dismissed;
  }
  function findPreviewSlotButton(slot) {
    const label = slot === "portrait" ? /\bportrait\b/i : /\bbody\b/i;
    return [...document.querySelectorAll(
      "flow-character-preview-panel flow-slot-chip-button button"
    )].find((button) => button.getClientRects().length > 0 && label.test(elText(button)));
  }
  function isPreviewSlotSelected(slot) {
    const button = findPreviewSlotButton(slot);
    if (button) return button.classList.contains("chip-button-active");
    return slot === "portrait" && !findPreviewSlotButton("body") && Boolean(document.querySelector("flow-character-image-preview"));
  }
  async function probePreviewControls() {
    const controls = [
      ...document.querySelectorAll(
        "flow-character-preview-panel [mattooltip], flow-character-preview-panel button"
      )
    ];
    await withLViewMapCapture(() => hoverProbe(controls.slice(0, 6)));
  }
  function isPreviewSlotOccupiedDom(slot) {
    const button = findPreviewSlotButton(slot);
    if (button) {
      const chip = button.closest("flow-slot-chip-button");
      if (chip?.querySelector("img[src]")) return true;
      const label = `${elText(button)} ${button.getAttribute("aria-label") || ""}`;
      if (/\bcreate\b/i.test(label)) return false;
      if (!button.classList.contains("chip-button-active")) return true;
      const previewImg = document.querySelector("flow-character-image-preview img.preview-image[src]")?.getAttribute("src")?.trim();
      if (previewImg) return true;
      const previewEl = document.querySelector("flow-character-image-preview");
      return !previewEl || !/\badd from project\b/i.test(elText(previewEl));
    }
    return slot === "portrait" && Boolean(
      document.querySelector("flow-character-image-preview img.preview-image[src]")?.getAttribute("src")?.trim()
    );
  }
  async function selectPreviewSlot(slot, deadline) {
    let clicked;
    while (performance.now() < deadline) {
      if (isPreviewSlotSelected(slot)) return true;
      const button = findPreviewSlotButton(slot);
      if (isVisibleEnabled(button) && button !== clicked) {
        clicked = button;
        await captureLViewAndClick(() => button.click());
      }
      await delay(100);
    }
    return false;
  }
  async function characterMediaOp(req) {
    const helper = runtimeState.store;
    const getMap = () => helper?.getTileMap?.();
    const action = String(req?.action || "").toLowerCase();
    if (action === "open_upload") {
      const wantSlot = normSlot(req?.slot);
      const deadline = performance.now() + UPLOAD_SLOT_TIMEOUT_MS;
      for (const prev of document.querySelectorAll("[data-flow-mcp-upload]")) {
        prev.removeAttribute("data-flow-mcp-upload");
      }
      if (dismissAllSnackbars()) await delay(100);
      if (!await selectPreviewSlot(wantSlot, deadline)) {
        return { ok: false, error: `character_${wantSlot}_slot_unavailable` };
      }
      const findPreviewUploadButton = () => findPreviewSlotActionButton(/^upload$|\bupload\b/i);
      let state = readPreviewSlotState(wantSlot);
      if (!state.previewComp) {
        await probePreviewControls();
        state = readPreviewSlotState(wantSlot);
        if (!state.previewComp && frontendBuild(readBuildLabel())?.characterPreview) {
          return { ok: false, error: "character_preview_not_bound" };
        }
      }
      while (performance.now() < deadline) {
        if (!state.isAreaBusy && (findPreviewUploadButton() || state.slotMediaId || state.imgSrc || state.compSrc)) break;
        await delay(100);
        state = readPreviewSlotState(wantSlot);
      }
      if (!isPreviewSlotSelected(wantSlot)) return { ok: false, error: "character_upload_slot_changed" };
      if (state.isAreaBusy) return { ok: false, error: "character_preview_busy" };
      const { previewComp, slotMediaId, compSrc, imgSrc } = state;
      const prevSrc = imgSrc || compSrc;
      const prevMediaId = slotMediaId;
      let capturedFileInput = null;
      const origInputClick = HTMLInputElement.prototype.click;
      const origShowPicker = typeof HTMLInputElement.prototype.showPicker === "function" ? HTMLInputElement.prototype.showPicker : null;
      HTMLInputElement.prototype.click = function() {
        if (this.type === "file") {
          capturedFileInput = this;
          return;
        }
        origInputClick.call(this);
      };
      if (origShowPicker) {
        HTMLInputElement.prototype.showPicker = function() {
          if (this.type === "file") {
            capturedFileInput = this;
            return;
          }
          origShowPicker.call(this);
        };
      }
      try {
        const uploadBtn = findPreviewUploadButton();
        if (uploadBtn) {
          const inner = uploadBtn.tagName === "FLOW-BUTTON" ? uploadBtn.querySelector("button") : null;
          (inner instanceof HTMLElement ? inner : uploadBtn).click();
        } else if (previewComp && (prevMediaId || prevSrc)) {
          void previewComp.upload();
        } else {
          const error = prevSrc && !previewComp ? "character_preview_not_bound" : "upload_button_not_found";
          return { ok: false, error };
        }
        await delay(250);
      } finally {
        HTMLInputElement.prototype.click = origInputClick;
        if (origShowPicker) HTMLInputElement.prototype.showPicker = origShowPicker;
      }
      if (!capturedFileInput) return { ok: false, error: "character_file_input_not_captured" };
      const fileInput = capturedFileInput;
      if (!document.contains(fileInput)) {
        fileInput.style.display = "none";
        document.body.appendChild(fileInput);
      }
      fileInput.setAttribute("data-flow-mcp-upload", "character");
      return {
        ok: true,
        selector: 'input[type="file"][data-flow-mcp-upload="character"]',
        prev_src: prevSrc,
        prev_media_id: prevMediaId,
        slot: wantSlot
      };
    }
    if (action === "check_upload") {
      const slot = normSlot(req?.slot);
      if (!isPreviewSlotSelected(slot)) return { ok: false, error: "character_upload_slot_changed" };
      const consentDialog = document.querySelector("flow-upload-consent-dialog");
      if (consentDialog && clickButtonByRegex(/^(?:i agree,\s*do not show again|i agree)$/i, consentDialog)) {
        await delay(150);
        return { ok: true, done: false, accepted_consent: true };
      }
      const prevSrc = String(req?.prev_src || "").trim();
      const prevMediaId = String(req?.prev_media_id || "").trim();
      const { slotMedia, slotMediaId, compSrc, imgSrc, isAreaBusy } = readPreviewSlotState(slot);
      const newMedia = Boolean(slotMediaId && slotMediaId !== prevMediaId);
      const failedMedia = slotMedia?.nf === "UPLOAD_FAILED" || slotMedia?.Zc === "failed";
      const failSnack = findSnackbarMatch(/failed to upload image(?: to character)?/i);
      const uploadedSnack = findSnackbarMatch(/image uploaded to character/i);
      if (newMedia && failedMedia || failSnack && !uploadedSnack) {
        const detail = failSnack?.text.match(/failed to upload image(?: to character)?/i)?.[0];
        return { ok: false, error: "character_upload_failed", slot, detail };
      }
      if (!isAreaBusy && (imgSrc && imgSrc !== prevSrc || newMedia && slotMedia?.Zc === "success" && compSrc || Boolean(uploadedSnack))) {
        if (uploadedSnack) clickButtonByRegex(/^dismiss$/i, uploadedSnack.bar);
        return { ok: true, done: true, src: imgSrc || compSrc, media_id: slotMediaId };
      }
      return { ok: true, done: false };
    }
    if (action === "check_look") {
      const errSnack = findSnackbarMatch(/failed to generate|couldn't generate|unable to generate|policy|violat/i);
      if (errSnack) return { ok: false, error: errSnack.text };
      const errTile = document.querySelector("flow-character-image-preview flow-error-tile");
      if (errTile) {
        return { ok: false, error: elText(errTile) || "character_look_generation_failed" };
      }
      const prevSrc = String(req?.prev_src || "").trim();
      const prevMediaId = String(req?.prev_media_id || "").trim();
      const { slotMedia, slotMediaId, compSrc, imgSrc, isAreaBusy } = readPreviewSlotState(normSlot(req?.slot));
      if (slotMedia?.Zc === "failed" || slotMedia?.Zc === "canceled" || Boolean(slotMedia?.nf)) {
        return { ok: false, error: String(slotMedia?.nf || slotMedia?.Zc || "character_look_generation_failed") };
      }
      let footerBusy = false;
      const footerEl = document.querySelector("flow-edit-character-footer");
      const footerLv = footerEl ? resolveLView(footerEl) : null;
      if (Array.isArray(footerLv)) {
        const { footerBusy: footerBusyKey } = characterPreviewFormat();
        for (const cand of footerLv) {
          try {
            const busyFn = readOwn(cand, footerBusyKey);
            if (typeof busyFn === "function" && Boolean(busyFn.call(cand))) {
              footerBusy = true;
              break;
            }
          } catch {
          }
        }
      }
      const isBusy = footerBusy || isAreaBusy;
      if (!isBusy && (slotMediaId && slotMediaId !== prevMediaId || imgSrc && imgSrc !== prevSrc)) {
        return { ok: true, done: true, media_id: slotMediaId, src: imgSrc || compSrc };
      }
      return { ok: true, done: false, busy: isBusy };
    }
    if (action !== "attach_and_look") {
      return { ok: false, error: `unknown_character_media_op:${action}` };
    }
    const charId = req?.character_id ? String(req.character_id).trim() : null;
    const applied = [];
    let completedAssets = 0;
    const previewSelector = "flow-character-preview-panel, flow-character-image-preview";
    if (!document.querySelector(previewSelector) && document.querySelector("flow-character-edit-page")) {
      for (let i = 0; i < 20 && !document.querySelector(previewSelector); i++) {
        await delay(100);
      }
    }
    const requiresBoundPreview = () => Boolean(
      frontendBuild(readBuildLabel())?.characterPreview && document.querySelector(previewSelector)
    );
    const ensurePreviewBound = async () => {
      let comp = getCharacterPreviewInstance();
      if (!comp) {
        await probePreviewControls();
        comp = getCharacterPreviewInstance();
      }
      return comp;
    };
    let previewCompBefore = await ensurePreviewBound();
    if (!previewCompBefore && requiresBoundPreview()) {
      return {
        ok: false,
        error: "character_preview_not_bound",
        completed_assets: 0
      };
    }
    if (Array.isArray(req?.asset_ids) && req.asset_ids.length > 0) {
      for (const [idx, aid] of req.asset_ids.entries()) {
        const targetTile = getMap()?.get(String(aid));
        const hasDisplayName = Boolean(targetTile?.displayName && String(targetTile.displayName).trim());
        const targetName = hasDisplayName && targetTile?.displayName ? String(targetTile.displayName).trim() : "";
        const targetPrimaryMediaId = targetTile?.primaryMediaId || targetTile?.Fb?.id || targetTile?.Fb?.mediaId || null;
        const targetUrl = pickTileUrl(targetTile);
        const targetFife = fifeBase(targetUrl);
        if (idx > 0) {
          previewCompBefore = await ensurePreviewBound();
          if (!previewCompBefore && requiresBoundPreview()) {
            return {
              ok: false,
              error: "character_preview_not_bound",
              applied,
              completed_assets: completedAssets
            };
          }
        }
        for (let w = 0; w < 30 && readPreviewSlotState("portrait").isAreaBusy; w++) await delay(100);
        previewCompBefore = getCharacterPreviewInstance() ?? previewCompBefore;
        const hasSlotMedia = (slot) => {
          if (previewCompBefore) {
            const media = previewCompBefore.media(slot);
            return Boolean(media?.id || media?.mediaId);
          }
          return isPreviewSlotOccupiedDom(slot);
        };
        const portraitOccupied = hasSlotMedia("portrait");
        const bodyOccupied = hasSlotMedia("body");
        const bodyBtn = findPreviewSlotButton("body");
        const canUseBody = isVisibleEnabled(bodyBtn);
        let wantBodySlot = false;
        if (portraitOccupied && !bodyOccupied && canUseBody) {
          wantBodySlot = true;
          if (!bodyBtn.classList.contains("chip-button-active")) {
            await captureLViewAndClick(() => bodyBtn.click());
            await delay(250);
          }
        } else if (portraitOccupied && (bodyOccupied || !canUseBody)) {
          const clearSlot = canUseBody && (idx > 0 || req.asset_ids.length === 1) ? "body" : "portrait";
          wantBodySlot = clearSlot === "body";
          const cleared = await clearPreviewSlot(clearSlot);
          if (cleared.ok !== true || cleared.deleted !== true && cleared.empty !== true) {
            return { ok: false, error: "character_slot_occupied", id: charId, applied, completed_assets: completedAssets };
          }
          previewCompBefore = getCharacterPreviewInstance();
        } else if (!isPreviewSlotSelected("portrait")) {
          await selectPreviewSlot("portrait", performance.now() + 5e3);
        }
        previewCompBefore ??= getCharacterPreviewInstance();
        const prevSlotMedia = wantBodySlot ? previewCompBefore?.media("body") : previewCompBefore?.media("portrait");
        const prevSlotMediaId = String(prevSlotMedia?.id || "").trim();
        const prevPreviewSrc = String(
          document.querySelector("flow-character-image-preview img.preview-image[src]")?.getAttribute("src") || previewCompBefore?.source() || ""
        ).trim();
        dismissAllSnackbars();
        const imageFrame = document.querySelector("flow-character-image-preview .image-frame");
        if (imageFrame) {
          const fr = imageFrame.getBoundingClientRect();
          imageFrame.dispatchEvent(
            new MouseEvent("mouseenter", {
              bubbles: false,
              clientX: fr.left + Math.max(2, fr.width / 2),
              clientY: fr.top + Math.max(2, fr.height / 2)
            })
          );
          await delay(120);
        }
        let clickedFromProject = false;
        await captureLViewAndClick(() => {
          const btn = findPreviewSlotActionButton(/\badd from project\b/i);
          if (btn) {
            btn.click();
            clickedFromProject = true;
          }
        });
        if (!clickedFromProject) {
          let openedAdd = false;
          await captureLViewAndClick(() => {
            const btn = findPreviewSlotActionButton(/\badd to character\b/i) ?? Array.from(
              document.querySelectorAll(
                "flow-character-preview-panel flow-add-menu button, flow-character-image-preview flow-add-menu button"
              )
            ).find((el) => !el.closest(NON_SLOT_CONTROL_SELECTOR) && isVisibleEnabled(el)) ?? null;
            if (btn) {
              btn.click();
              openedAdd = true;
            }
          });
          if (!openedAdd) {
            const err = hasSlotMedia(wantBodySlot ? "body" : "portrait") ? "character_slot_occupied" : "add_to_character_button_not_found";
            return { ok: false, error: err, id: charId, applied, completed_assets: completedAssets };
          }
          await delay(220);
          const directBtn = findPreviewSlotActionButton(/\badd from project\b/i);
          const clickedMenu = directBtn ? (directBtn.click(), true) : Array.from(document.querySelectorAll('.cdk-overlay-pane, [role="menu"], [role="dialog"]')).filter((p) => !p.closest(NON_SLOT_CONTROL_SELECTOR)).some((p) => clickButtonByRegex(/\badd from project\b/i, p));
          if (!clickedMenu) {
            await dismissOverlay();
            return { ok: false, error: "add_from_project_menu_not_found", id: charId, applied, completed_assets: completedAssets };
          }
        }
        let overlay = null;
        for (let i = 0; i < 20; i++) {
          overlay = Array.from(
            document.querySelectorAll(
              'flow-media-picker-dialog, [role="dialog"], .cdk-overlay-pane, [role="listbox"]'
            )
          ).find(
            (el) => !el.querySelector(".loading-container, flow-voice-preview-pane") && Boolean(
              el.querySelector(
                'flow-add-menu-asset-item, flow-grid-tile-container, [role="option"], img[src]'
              )
            )
          ) || null;
          if (overlay) break;
          await delay(150);
        }
        const overlayRoot = overlay || document;
        const search = document.querySelector(
          'input[aria-label="Search assets"], input[placeholder*="Search" i]'
        );
        if (hasDisplayName && (search instanceof HTMLInputElement || search instanceof HTMLTextAreaElement) && isVisibleEnabled(search)) {
          search.focus();
          setNativeValue(search, targetName);
          await delay(300);
        }
        const lowName = hasDisplayName ? targetName.toLowerCase() : "";
        const matchTarget = {
          id: String(aid),
          primaryMediaId: targetPrimaryMediaId,
          lowName,
          url: targetUrl,
          fife: targetFife
        };
        const matchesTarget = (el) => pickerElementMatches(el, matchTarget, "img[src]");
        const assetMenuItems = Array.from(
          overlayRoot.querySelectorAll("flow-add-menu-asset-item")
        );
        let hit = assetMenuItems.find(matchesTarget) || null;
        if (hit) {
          hit = hit.closest("button") || hit;
        } else {
          const items = Array.from(
            overlayRoot.querySelectorAll(
              'flow-grid-tile-container, [role="option"], [data-testid*="asset"], [class*="tile"], button, [role="button"]'
            )
          );
          hit = items.find(matchesTarget) || null;
        }
        let picked = false;
        if (hit instanceof HTMLElement) {
          hit.click();
          picked = true;
        } else {
          const popEl = overlayRoot.querySelector("flow-add-menu-popover-content") || document.querySelector("flow-add-menu-popover-content");
          const popLv = popEl ? resolveLView(popEl) : null;
          if (Array.isArray(popLv)) {
            const { pickerAssets, pickerSelect } = characterPreviewFormat();
            for (const cand of popLv) {
              const listFn = readOwn(cand, pickerAssets);
              const pickFn = readOwn(cand, pickerSelect);
              if (typeof listFn !== "function" || typeof pickFn !== "function") {
                continue;
              }
              const list = listFn.call(cand);
              const m = Array.isArray(list) ? list.find((a) => pickerAssetMatches(a, matchTarget)) || (lowName ? list.find(
                (a) => String(
                  readOwn(a, "title") || readOwn(a, "displayName") || ""
                ).toLowerCase().includes(lowName)
              ) : null) : null;
              if (m) {
                pickFn.call(cand, m, new MouseEvent("click"));
                picked = true;
                break;
              }
            }
          }
        }
        if (!picked) {
          await dismissOverlay();
          return { ok: false, error: `reference_asset_not_found:${aid}` };
        }
        await delay(250);
        clickButtonByRegex(
          /^(?:add media|add to character|add|done|confirm|select)$/i,
          overlayRoot
        );
        let refAdded = false;
        for (let i = 0; i < 40; i++) {
          await delay(250);
          const failAttach = findSnackbarMatch(
            /failed to add image|failed to update character/i
          );
          if (failAttach) {
            await dismissOverlay();
            return { ok: false, error: failAttach.text, id: charId };
          }
          const okAttach = findSnackbarMatch(
            /image added to character|added to character/i
          );
          if (okAttach) {
            clickButtonByRegex(/^dismiss$/i, okAttach.bar);
            refAdded = true;
            break;
          }
          const stNow = readPreviewSlotState(wantBodySlot ? "body" : "portrait");
          if (!stNow.isAreaBusy) {
            if (stNow.slotMediaId && stNow.slotMediaId !== prevSlotMediaId || (stNow.imgSrc || stNow.compSrc) && (stNow.imgSrc || stNow.compSrc) !== prevPreviewSrc) {
              refAdded = true;
              break;
            }
          }
        }
        await dismissOverlay();
        applied.push(refAdded ? `ref:${aid}` : `ref_clicked:${aid}`);
        completedAssets = idx + 1;
      }
    }
    let lookSubmitPoint = null;
    let lookMeta = {};
    if (req?.look_prompt) {
      const footerRoot = document.querySelector(
        "flow-edit-character-footer, flow-character-prompt-box"
      );
      const tb = footerRoot?.querySelector(
        '.ProseMirror[contenteditable="true"], [role="textbox"][contenteditable="true"], textarea'
      ) || Array.from(
        document.querySelectorAll(
          '.ProseMirror[contenteditable="true"], [role="textbox"][contenteditable="true"], textarea'
        )
      ).find((el) => !el.closest("flow-character-form")) || null;
      if (!(tb instanceof HTMLElement)) {
        return { ok: false, error: "character_prompt_box_not_found", id: charId };
      }
      const activeBodyChip = Array.from(
        document.querySelectorAll(
          "flow-character-preview-panel flow-slot-chip-button button.chip-button.chip-button-active"
        )
      ).some((b) => /\bbody\b/i.test(elText(b)));
      const lookSlot = activeBodyChip ? "body" : "portrait";
      let beforeLook = readPreviewSlotState(lookSlot);
      if (!beforeLook.previewComp) {
        await probePreviewControls();
        beforeLook = readPreviewSlotState(lookSlot);
        if (!beforeLook.previewComp && requiresBoundPreview()) {
          return {
            ok: false,
            error: "character_preview_not_bound",
            applied,
            completed_assets: completedAssets
          };
        }
      }
      const prevLookMediaId = beforeLook.slotMediaId;
      const prevLookSrc = beforeLook.imgSrc || beforeLook.compSrc;
      await writePromptBox(tb, req.look_prompt, {
        seeds: [
          document.querySelector("flow-character-prompt-box"),
          document.querySelector("flow-edit-character-footer")
        ],
        excludeSelector: "flow-prompt-box",
        hoverScopeSelector: "flow-character-prompt-box",
        trySettingsClick: false
      });
      const btnRoot = footerRoot || document;
      let startBtn = null;
      for (let i = 0; i < 40; i++) {
        const exact = btnRoot.querySelector('button[aria-label="Start generation"]');
        if (isVisibleEnabled(exact)) {
          startBtn = exact;
          break;
        }
        const cand = Array.from(
          btnRoot.querySelectorAll("button, [role='button']")
        ).find((b) => {
          if (!isVisibleEnabled(b)) return false;
          if (b.closest(
            "flow-character-form, .cdk-overlay-pane, [role='menu'], [role='listbox']"
          )) {
            return false;
          }
          const lbl = (b.getAttribute("aria-label") || elText(b)).trim();
          if (/select model|format|personal_recommendations/i.test(lbl)) {
            return false;
          }
          return /\b(?:start generation|generate|create|arrow_forward)\b/i.test(
            lbl
          );
        });
        if (cand) {
          startBtn = cand;
          break;
        }
        await delay(100);
      }
      if (!startBtn) {
        const exactDisabled = btnRoot.querySelector(
          'button[aria-label="Start generation"]'
        );
        return {
          ok: false,
          error: exactDisabled ? "character_generate_button_disabled" : "character_generate_button_not_found",
          id: charId
        };
      }
      startBtn.scrollIntoView({ block: "center", inline: "nearest" });
      await delay(40);
      const r = startBtn.getBoundingClientRect();
      if (!(r.width > 0 && r.height > 0)) {
        return {
          ok: false,
          error: "character_generate_button_zero_rect",
          id: charId
        };
      }
      lookSubmitPoint = {
        x: r.left + r.width / 2,
        y: r.top + r.height / 2
      };
      lookMeta = {
        look_slot: lookSlot,
        prev_look_media_id: prevLookMediaId,
        prev_look_src: prevLookSrc
      };
      applied.push("look_prompt_prepared");
      await delay(100);
    }
    return {
      ok: true,
      id: charId,
      applied,
      ...lookMeta,
      ...lookSubmitPoint ? { look_submit_point: lookSubmitPoint } : {}
    };
  }

  // ts/character_ops.ts
  async function characterOp(req) {
    const helper = runtimeState.store;
    const getMap = () => runtimeState.store?.getTileMap?.();
    const action = String(req?.action || "").toLowerCase();
    if (action === "open_editor") {
      const pid = String(req?.project_id || "").trim();
      const cid = String(req?.character_id || "").trim();
      if (!pid || !cid) {
        return { ok: false, error: "missing_character_route_ids" };
      }
      const targetSuffix = `/character/${cid}`;
      if (!location.pathname.includes(targetSuffix)) {
        const router = findRouter();
        if (!router) {
          return { ok: false, error: "angular_router_not_found" };
        }
        await navigateSpa(router, ["/project", pid, "character", cid]);
      }
      let ready = false;
      for (let i = 0; i < 60; i += 1) {
        const hasUrl = location.pathname.includes(targetSuffix);
        const hasEditor = Boolean(
          document.querySelector(
            "flow-character-edit-page, flow-character-preview-panel, flow-character-image-preview, flow-character-form"
          )
        );
        if (hasUrl && hasEditor) {
          ready = true;
          break;
        }
        await delay(100);
      }
      if (!ready) {
        return {
          ok: false,
          error: "character_editor_timeout",
          path: location.pathname
        };
      }
      if (runtimeState.projectId === pid && helper?.isCurrent()) {
        runtimeState.routePath = location.pathname;
      } else if (helper && !helper.isCurrent()) {
        clearStore();
      }
      return { ok: true, spa: true, path: location.pathname };
    }
    if (action === "finish") {
      const backBtn = document.querySelector(
        'flow-character-edit-header .back-button, button[aria-label="Go back"]'
      );
      let closed = clickButtonByRegex(/^(?:done(?: editing)?|go back)$/i, document);
      if (!closed && isVisibleEnabled(backBtn)) {
        backBtn.click();
        closed = true;
      }
      for (let i = 0; i < 25; i++) {
        if (!location.pathname.includes("/character/")) break;
        await delay(100);
      }
      const exited = !location.pathname.includes("/character/");
      let inWorkspace = false;
      if (exited) {
        for (let i = 0; i < 20; i++) {
          if (document.querySelector("flow-project-page, flow-grid-tile-container")) {
            inWorkspace = true;
            break;
          }
          await delay(100);
        }
      }
      clearStore();
      return { ok: true, closed, in_workspace: inWorkspace };
    }
    if (!activeProjectStoreFormat()) {
      clearStore();
      return { ok: false, error: "unsupported_front_end" };
    }
    if (helper && !helper.isCurrent()) clearStore();
    const activeHelper = runtimeState.store;
    const projectMatch = /\/project\/([^/?#]+)/.exec(location.pathname || "");
    const currentPid = projectMatch ? projectMatch[1] : null;
    let charId = req?.character_id ? String(req.character_id).trim() : null;
    if (action === "create") {
      if (!activeHelper) {
        return { ok: false, error: "store_not_bound" };
      }
      if (!activeHelper.isReady()) {
        return { ok: false, error: "store_loading" };
      }
      if (!activeHelper.mutate) {
        return { ok: false, error: "store_mutate_missing" };
      }
      const tileMap2 = activeHelper.getTileMap();
      const existingIds = /* @__PURE__ */ new Set();
      if (tileMap2 instanceof Map) {
        for (const [k, v] of tileMap2.entries()) {
          if (String(v?.type || "").toUpperCase() === "CHARACTER") {
            existingIds.add(String(v?.id ?? k));
          }
        }
      }
      const charName = String(req?.name || "Character").trim() || "Character";
      let resolveDe = () => {
      };
      let rejectDe = () => {
      };
      let resolvedTile = null;
      let mutateErr = null;
      const dePromise = new Promise((res, rej) => {
        resolveDe = res;
        rejectDe = rej;
      });
      dePromise.then(
        (v) => {
          resolvedTile = v;
        },
        (e) => {
          const errObj = e;
          mutateErr = String(errObj?.message || e || "create_entity_failed");
        }
      );
      const format = characterCreateFormat();
      const completion = { resolve: resolveDe, reject: rejectDe };
      const payload = {
        type: "create_entity",
        displayName: charName
      };
      for (const key of format.entityKinds) payload[key] = 1;
      for (const key of format.collections) payload[key] = void 0;
      for (const key of format.completions) payload[key] = completion;
      const mutatePromise = Promise.resolve(activeHelper.mutate(payload)).then(
        (v) => {
          for (const key of format.created) {
            const created = readOwn(v, key);
            if (created) {
              if (!resolvedTile) resolvedTile = created;
              break;
            }
          }
        },
        (e) => {
          if (!mutateErr) {
            const errObj = e;
            mutateErr = String(errObj?.message || e || "create_entity_failed");
          }
        }
      );
      const resolvedId = () => {
        if (resolvedTile && typeof resolvedTile === "object") {
          const id = resolvedTile.id;
          if (id) return String(id);
        }
        return null;
      };
      for (let i = 0; i < 80; i++) {
        if (mutateErr) {
          return { ok: false, error: mutateErr };
        }
        const directId = resolvedId();
        if (directId) {
          charId = directId;
          break;
        }
        const mNow = getMap();
        if (mNow instanceof Map) {
          for (const [k, v] of mNow.entries()) {
            if (String(v?.type || "").toUpperCase() === "CHARACTER") {
              const cid = String(v?.id ?? k);
              if (!existingIds.has(cid)) {
                charId = cid;
                break;
              }
            }
          }
        }
        if (charId) break;
        await delay(100);
      }
      if (mutateErr) {
        return { ok: false, error: mutateErr };
      }
      if (!charId) {
        await Promise.race([mutatePromise, delay(200)]).catch(() => {
        });
        if (mutateErr) return { ok: false, error: mutateErr };
        const directId = resolvedId();
        if (directId) charId = directId;
      }
      if (!charId) {
        return { ok: false, error: "created_character_id_not_found" };
      }
      const needsPageUpdate = Boolean(
        req?.voice || Array.isArray(req?.asset_ids) && req.asset_ids.length > 0 || req?.look_prompt
      );
      if (needsPageUpdate) {
        return {
          ok: true,
          id: charId,
          name: charName,
          need_update_on_page: true,
          applied: ["create_entity"]
        };
      }
      return {
        ok: true,
        id: charId,
        name: charName,
        applied: ["create_entity"]
      };
    }
    if (action === "update") {
      if (!charId) return { ok: false, error: "missing_character_id" };
      if (!location.pathname.includes(`/character/${charId}`)) {
        if (currentPid) {
          return {
            ok: false,
            need_navigate: buildProjectUrl(currentPid, ["character", charId])
          };
        }
        return { ok: false, error: "not_in_project_route" };
      }
      if (activeHelper && !activeHelper.isReady()) {
        return { ok: false, error: "store_loading" };
      }
      for (let i = 0; i < 50; i++) {
        if (document.querySelector(
          'flow-character-form, flow-character-image-preview, input[aria-label="Character name"]'
        )) {
          break;
        }
        await delay(100);
      }
      const applied = [];
      if (req?.name) {
        const nameStr = String(req.name).trim();
        const nameInput = document.querySelector(
          'input[aria-label="Character name"]'
        );
        if (nameInput instanceof HTMLInputElement) {
          nameInput.focus();
          setNativeValue(nameInput, nameStr, true);
          applied.push("ui_name");
          await delay(150);
        }
        if (charId && activeHelper?.rename) {
          try {
            await activeHelper.rename(charId, nameStr);
            applied.push("store_name");
          } catch (err) {
            return {
              ok: false,
              error: err instanceof Error ? err.message : String(err ?? "rename_failed")
            };
          }
        }
      }
      return {
        ok: true,
        id: charId,
        name: req?.name || null,
        applied
      };
    }
    return { ok: false, error: `unknown_character_op:${action}` };
  }

  // ts/character_voices.ts
  var formComponents = /* @__PURE__ */ new WeakMap();
  var probedForms = /* @__PURE__ */ new WeakSet();
  async function characterVoiceOp(req) {
    const format = characterVoiceFormat();
    function isFormBusy(comp) {
      const busyFn = format.busy ? readOwn(comp, format.busy) : void 0;
      return typeof busyFn === "function" && Boolean(busyFn.call(comp));
    }
    function getCharacterFormInstance() {
      const form = document.querySelector("flow-character-form");
      if (!form) return null;
      const isDisposed = (cand) => {
        const lc = readOwn(cand, format.lifecycle);
        return Boolean(lc && typeof lc === "object" && readOwn(lc, format.destroyed));
      };
      const cached = formComponents.get(form);
      if (cached && !isDisposed(cached)) {
        return cached;
      }
      const isBasicObj = (cand) => Boolean(
        cand && typeof cand === "object" && !Array.isArray(cand) && !(cand instanceof Node) && !(cand instanceof Map) && !(cand instanceof Set) && cand !== window && cand !== document && !isDisposed(cand)
      );
      const hasVoiceSignals = (cand) => typeof readOwn(cand, format.voiceMap) === "function" && typeof readOwn(cand, format.selectedVoice) === "function";
      const isExactComp = (cand) => isBasicObj(cand) && hasVoiceSignals(cand);
      const isFormComp = (cand) => {
        if (!isBasicObj(cand)) return false;
        if (hasVoiceSignals(cand)) {
          return true;
        }
        try {
          return Object.values(cand).includes("Select a voice");
        } catch {
          return false;
        }
      };
      const scanLView = (rootLv, predicate) => {
        const visited = /* @__PURE__ */ new Set();
        const walk = (lv, depth) => {
          if (!Array.isArray(lv) || depth > 2 || visited.has(lv)) return null;
          visited.add(lv);
          for (let i = 0; i < lv.length; i++) {
            const item = lv[i];
            if (predicate(item)) return item;
            if (depth < 2 && Array.isArray(item)) {
              const nested = walk(item, depth + 1);
              if (nested) return nested;
            }
          }
          return null;
        };
        return walk(rootLv, 0);
      };
      const formNg = form.__ngContext__;
      const direct = scanLView(formNg, isExactComp) || scanLView(formNg, isFormComp);
      if (direct) {
        formComponents.set(form, direct);
        return direct;
      }
      if (typeof formNg !== "number" || probedForms.has(form)) {
        return null;
      }
      probedForms.add(form);
      const seenMaps = /* @__PURE__ */ new Set();
      const seenLViews = [];
      const stop = startMapCapture((map, _key, value, write) => {
        seenMaps.add(map);
        if (write && Array.isArray(value)) seenLViews.push(value);
      });
      try {
        const r = form.getBoundingClientRect();
        const cx = r.left + Math.min(24, Math.max(2, r.width / 2));
        const cy = r.top + Math.min(24, Math.max(2, r.height / 2));
        form.dispatchEvent(
          new PointerEvent("pointerenter", {
            bubbles: false,
            clientX: cx,
            clientY: cy
          })
        );
        form.dispatchEvent(
          new MouseEvent("mouseenter", {
            bubbles: false,
            clientX: cx,
            clientY: cy
          })
        );
        for (const el of form.querySelectorAll(
          "flow-character-voice-button, [mattooltip], button"
        )) {
          const er = el.getBoundingClientRect();
          const ex = er.left + Math.min(12, Math.max(2, er.width / 2));
          const ey = er.top + Math.min(12, Math.max(2, er.height / 2));
          el.dispatchEvent(
            new MouseEvent("mouseenter", {
              bubbles: false,
              clientX: ex,
              clientY: ey
            })
          );
          el.dispatchEvent(
            new MouseEvent("mouseleave", {
              bubbles: false,
              clientX: ex,
              clientY: ey
            })
          );
        }
        for (const inp of form.querySelectorAll("input, textarea")) {
          inp.dispatchEvent(new FocusEvent("blur", { bubbles: false }));
        }
      } finally {
        stop();
      }
      const idx = formNg;
      const findAcrossCaptured = (predicate) => {
        for (const lv of seenLViews) {
          const hit2 = scanLView(lv, predicate);
          if (hit2) return hit2;
        }
        for (const sm of seenMaps) {
          try {
            const directIdxHit = scanLView(sm.get(idx), predicate);
            if (directIdxHit) return directIdxHit;
            for (const v of sm.values()) {
              const hit2 = scanLView(v, predicate);
              if (hit2) return hit2;
            }
          } catch {
          }
        }
        return null;
      };
      const hit = findAcrossCaptured(isExactComp) || findAcrossCaptured(isFormComp);
      if (hit) {
        formComponents.set(form, hit);
        return hit;
      }
      return null;
    }
    function readVoiceMap(comp) {
      if (!comp) return null;
      try {
        const mapFn = readOwn(comp, format.voiceMap);
        const voiceMap = typeof mapFn === "function" ? mapFn.call(comp) : null;
        return voiceMap instanceof Map ? voiceMap : null;
      } catch {
        return null;
      }
    }
    function readVoicesFromComponent(comp) {
      if (!comp) return [];
      const items = [];
      const seen = /* @__PURE__ */ new Set();
      const pushItem = (raw) => {
        if (!raw || typeof raw !== "object") return;
        const entry = raw;
        const id = String(entry.id ?? entry.name ?? "").trim();
        const name = String(entry.title || entry.name || id).trim();
        const key = (id || name).toLowerCase();
        if (!key || seen.has(key)) return;
        seen.add(key);
        items.push({
          id: id || name,
          name: name || id,
          description: entry.description ? String(entry.description) : null,
          _raw: entry
        });
      };
      const voiceMap = readVoiceMap(comp);
      if (voiceMap) {
        for (const v of voiceMap.values()) pushItem(v);
      }
      return items;
    }
    async function waitForVoiceHost(maxTicks = 40) {
      for (let i = 0; i < maxTicks; i++) {
        if (document.querySelector(
          "flow-character-form, flow-character-voice-button"
        )) {
          return true;
        }
        await delay(100);
      }
      return false;
    }
    async function waitForComponentVoices(maxTicks = 35) {
      await waitForVoiceHost(40);
      let lastComp = null;
      for (let i = 0; i < maxTicks; i++) {
        if (i === 10) {
          const form = document.querySelector("flow-character-form");
          if (form) probedForms.delete(form);
        }
        lastComp = getCharacterFormInstance();
        const voiceMap = readVoiceMap(lastComp);
        const voices = readVoicesFromComponent(lastComp);
        if (voices.length > 0) {
          return { comp: lastComp, voices };
        }
        if (format.emptyMap && lastComp && voiceMap && voiceMap.size === 0 && !isFormBusy(lastComp)) {
          return { comp: lastComp, voices: [] };
        }
        await delay(100);
      }
      return { comp: lastComp, voices: [] };
    }
    function hasVoiceDialogItems(overlay) {
      if (!overlay || overlay.querySelector(".loading-container")) {
        return false;
      }
      return overlay.querySelectorAll(
        "flow-add-menu-asset-item, .asset-title, .voice-card-name"
      ).length > 0 || Array.from(overlay.querySelectorAll("button")).some(
        (b) => /voice_selection/.test(elText(b))
      );
    }
    async function openVoiceModal() {
      if (hasVoiceDialogItems(voicePane())) return true;
      await waitForVoiceHost(40);
      const findVoiceBtn = () => {
        const host = document.querySelector("flow-character-voice-button");
        if (host) {
          const inner = Array.from(
            host.querySelectorAll(
              ".voice-selector-empty-btn, .voice-card-start-btn, button, [role='button']"
            )
          ).find(isVisibleEnabled);
          if (inner) return inner;
        }
        return Array.from(document.querySelectorAll('button, [role="button"]')).find(
          (el) => isVisibleEnabled(el) && /select a voice|change voice|\bvoice\b/i.test(
            (el.getAttribute("aria-label") || elText(el)).trim()
          )
        ) || null;
      };
      let hostBtn = null;
      for (let i = 0; i < 40; i++) {
        hostBtn = findVoiceBtn();
        if (hostBtn) break;
        await delay(100);
      }
      if (!hostBtn) {
        hostBtn = document.querySelector("flow-character-voice-button");
      }
      if (!(hostBtn instanceof HTMLElement)) return false;
      hostBtn.click();
      for (let i = 0; i < 60; i++) {
        await delay(100);
        if (hasVoiceDialogItems(voicePane())) {
          return true;
        }
      }
      return false;
    }
    async function scrapeVoices() {
      const comp = getCharacterFormInstance();
      const items = [];
      const seen = /* @__PURE__ */ new Set();
      for (const v of readVoicesFromComponent(comp)) {
        const key = (v.id || v.name).toLowerCase();
        if (!seen.has(key)) {
          seen.add(key);
          items.push(v);
        }
      }
      const overlay = voicePane();
      const root = overlay || document;
      const ctrlRe = /^(?:select a voice|add to character|close|cancel|done|search|clear search)$/i;
      for (const assetItem of root.querySelectorAll("flow-add-menu-asset-item")) {
        const titleEl = assetItem.querySelector(".asset-title");
        const descEl = assetItem.querySelector(".asset-description");
        const name = elText(titleEl);
        if (!name || ctrlRe.test(name) || seen.has(name.toLowerCase())) continue;
        seen.add(name.toLowerCase());
        const desc = elText(descEl);
        items.push({ id: name, name, description: desc || null, _raw: null });
      }
      const cards = Array.from(
        root.querySelectorAll('[class*="voice-card"]')
      ).filter((c) => c.querySelector(".voice-card-name"));
      for (const card of cards) {
        const nameEl = card.querySelector(".voice-card-name");
        const name = elText(nameEl);
        if (!name || ctrlRe.test(name) || seen.has(name.toLowerCase())) continue;
        seen.add(name.toLowerCase());
        const fullText = elText(card).replace(/\s+/g, " ").trim();
        items.push({
          id: name,
          name,
          description: fullText.replace(name, "").trim() || null,
          _raw: null
        });
      }
      if (overlay) {
        const rows = overlay.querySelectorAll(
          '[role="option"], [role="menuitem"], button, [class*="item"], [class*="tile"], [class*="card"]'
        );
        for (const row of rows) {
          if (!isVisibleEnabled(row) || row.closest("flow-add-menu-asset-item") || row.querySelector("flow-add-menu-asset-item, .voice-card-name")) {
            continue;
          }
          const lines = elText(row).split(/\r?\n/).map((s) => s.trim()).filter((s) => Boolean(s) && !VOICE_ICON_WORDS.has(s));
          const name = lines[0] || "";
          if (!name || ctrlRe.test(name)) continue;
          const exists = items.some(
            (x) => x.name.toLowerCase() === name.toLowerCase() || x.id.toLowerCase() === name.toLowerCase()
          );
          if (!exists && !seen.has(name.toLowerCase())) {
            seen.add(name.toLowerCase());
            items.push({
              id: name,
              name,
              description: lines.slice(1).join(" - ") || null,
              _raw: null
            });
          }
        }
      }
      return items;
    }
    const action = String(req?.action || "").toLowerCase();
    if (action === "list_voices") {
      const { voices: compVoices } = await waitForComponentVoices(35);
      if (compVoices.length > 0) {
        return {
          ok: true,
          voices: compVoices.map(({ id, name, description }) => ({
            id,
            name,
            description
          }))
        };
      }
      const opened = await openVoiceModal();
      const voices = opened ? await scrapeVoices() : [];
      await dismissOverlay();
      if (!opened || voices.length === 0) {
        return { ok: false, error: "voice_picker_not_available" };
      }
      return {
        ok: true,
        voices: voices.map(({ id, name, description }) => ({
          id,
          name,
          description
        }))
      };
    }
    if (action === "set_voice") {
      const charId = req?.character_id ? String(req.character_id).trim() : null;
      const want = String(req?.voice || "").trim().toLowerCase();
      if (!want) {
        return { ok: true, applied: [] };
      }
      const { comp, voices: compVoices } = await waitForComponentVoices(35);
      const findVoice = (list, exact) => list.find((v) => {
        const nm = (v.name || "").trim().toLowerCase();
        const vid = (v.id || "").trim().toLowerCase();
        const shortVid = vid.replace(/^voices\//i, "");
        return exact ? nm === want || vid === want || shortVid === want : nm.includes(want) || vid.includes(want) || shortVid.includes(want);
      });
      const matchedComp = findVoice(compVoices, true) || findVoice(compVoices, false);
      const recordSetter = readOwn(comp, format.selectedRecord);
      const idSetter = readOwn(comp, format.selectedVoice);
      const changeEmitter = readOwn(comp, format.changeEmitter);
      if (comp && matchedComp?._raw && typeof recordSetter?.set === "function" && typeof idSetter?.set === "function" && typeof changeEmitter?.emit === "function") {
        for (let i = 0; i < 20; i++) {
          if (!isFormBusy(comp)) break;
          await delay(100);
        }
        recordSetter.set(matchedComp._raw);
        idSetter.set(matchedComp.id);
        changeEmitter.emit(matchedComp.id);
        await delay(700);
        return { ok: true, id: charId, applied: ["voice"] };
      }
      const opened = await openVoiceModal();
      if (!opened) {
        return { ok: false, error: "voice_picker_not_available", id: charId };
      }
      const overlay = voicePane() || document;
      const ctrlRe = /^(?:select a voice|add to character|close|cancel|done|search|clear search)$/i;
      const rowTitle = (el) => (elText(el.querySelector(".asset-title")) || elText(el.querySelector(".voice-card-name")) || elText(el).split(/\r?\n/).map((s) => s.trim()).find((s) => Boolean(s) && !VOICE_ICON_WORDS.has(s)) || "").trim();
      const assetItems = Array.from(
        overlay.querySelectorAll("flow-add-menu-asset-item")
      );
      const findAssetItem = (exact) => assetItems.find((item) => {
        const nm = elText(item.querySelector(".asset-title")).toLowerCase();
        return Boolean(nm) && (exact ? nm === want : nm.includes(want));
      });
      const matchedAssetItem = findAssetItem(true) || findAssetItem(false);
      let matchedTarget = matchedAssetItem ? matchedAssetItem.closest("button") || matchedAssetItem : null;
      if (!matchedTarget) {
        const candidates = Array.from(
          overlay.querySelectorAll(
            '[class*="voice-card"], [role="option"], [role="menuitem"], button, [class*="item"], [class*="tile"], [class*="card"]'
          )
        ).filter((el) => {
          if (!isVisibleEnabled(el)) return false;
          const firstLine = rowTitle(el);
          return Boolean(firstLine) && !ctrlRe.test(firstLine);
        });
        const findOverlayCard = (exact) => candidates.find((card) => {
          const nm = rowTitle(card).toLowerCase();
          return exact ? nm === want : nm.includes(want);
        });
        matchedTarget = findOverlayCard(true) || findOverlayCard(false) || null;
      }
      if (!matchedTarget) {
        const scraped = await scrapeVoices();
        const available2 = scraped.map((v) => v.name);
        await dismissOverlay();
        return {
          ok: false,
          error: `voice_not_found:${req.voice}`,
          available_voices: available2
        };
      }
      const selectBtn = matchedTarget.querySelector(".voice-card-start-btn, button") || matchedTarget;
      if (selectBtn instanceof HTMLElement) {
        selectBtn.click();
      }
      await delay(250);
      clickButtonByRegex(
        /^(?:add to character|done|apply|confirm|select)$/i,
        overlay
      );
      await delay(600);
      await dismissOverlay();
      return { ok: true, id: charId, applied: ["voice"] };
    }
    return { ok: false, error: `unknown_voice_op:${action}` };
  }

  // ts/check_auth.ts
  var APP_CONFIG_RPC_ID = "cPZSdc";
  var DEFAULT_DATA_PREFIX = "/_/AiSandboxAngularFrontend/";
  var WIZ_READY_WAIT_MS = 1500;
  var PROBE_TIMEOUT_MS = 5e3;
  var NON_WORKSPACE_SEGMENT_PREFIXES = [
    "/unsupported-country",
    "/unsupported-browser",
    "/unavailable",
    "/age-restricted",
    "/privacy",
    "/credits-terms",
    "/about",
    "/flow/about",
    "/academy",
    "/shared/tool",
    "/shared",
    "/flow/shared/tool",
    "/flow/shared",
    "/tools/flow/shared/tool",
    "/tools/flow/shared",
    "/404",
    "/login",
    "/tools/flow/about",
    "/tools/flow/login"
  ];
  var SIGN_IN_SELECTOR = 'flow-landing-page, a[aria-label="Sign in" i], button[aria-label="Sign in" i], button[aria-label="Create with Google Flow" i], a[href*="accounts.google.com/ServiceLogin" i], a[href*="accounts.google.com/v3/signin" i], a[href*="accounts.google.com/InteractiveLogin" i]';
  function hasSegmentPrefix(path, prefix) {
    return path === prefix || path.startsWith(`${prefix}/`);
  }
  function normalizePathname(raw) {
    const lower = (raw || "/").trim().toLowerCase();
    const withSlash = lower.startsWith("/") ? lower : `/${lower}`;
    const trimmed = withSlash.replace(/\/+$/, "");
    return trimmed || "/";
  }
  function isNonWorkspaceFlowPath(pathname) {
    const clean = normalizePathname(pathname);
    const rel = clean === "/fx" ? "/" : clean.startsWith("/fx/") ? clean.slice(3) : clean;
    if (rel === "/flow") {
      return true;
    }
    return NON_WORKSPACE_SEGMENT_PREFIXES.some(
      (prefix) => hasSegmentPrefix(rel, prefix)
    );
  }
  function isWorkspaceLocation(hostname, pathname) {
    const host = (hostname || "").toLowerCase();
    const clean = normalizePathname(pathname);
    const onLabsHost = host === "labs.google" || host.endsWith(".labs.google");
    if (host !== "flow.google.com" && !onLabsHost) {
      return false;
    }
    if (onLabsHost && !hasSegmentPrefix(clean, "/fx/tools/flow")) {
      return false;
    }
    return !isNonWorkspaceFlowPath(clean);
  }
  function authResult(signedIn, explicitSignedOut, tokenExpired, status, reason) {
    return {
      signed_in: signedIn,
      explicit_signed_out: explicitSignedOut,
      token_expired: tokenExpired,
      status,
      reason,
      title: document.title || "",
      path: (location.pathname || "/").toLowerCase()
    };
  }
  async function waitForWizData() {
    const deadline = Date.now() + WIZ_READY_WAIT_MS;
    while (!window.WIZ_global_data && document.readyState === "loading" && Date.now() < deadline) {
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  }
  function resolveDataPrefix(raw) {
    const trimmed = typeof raw === "string" ? raw.trim() : "";
    if (!trimmed) {
      return DEFAULT_DATA_PREFIX;
    }
    const leading = trimmed.startsWith("/") ? trimmed : `/${trimmed}`;
    return leading.endsWith("/") ? leading : `${leading}/`;
  }
  function parseProbeEnvelope(text, status) {
    let verifiedConfig = false;
    for (const rawLine of text.split(/\r?\n/)) {
      const line = rawLine.replace(/^\)\]\}'\s*/, "").trim();
      if (!line.startsWith("[")) {
        continue;
      }
      let entries;
      try {
        entries = JSON.parse(line);
      } catch {
        continue;
      }
      if (!Array.isArray(entries)) {
        continue;
      }
      for (const entry of entries) {
        if (!Array.isArray(entry)) {
          continue;
        }
        if (entry[0] === "xsrf") {
          return authResult(false, false, true, status, "xsrf_expired");
        }
        if (entry[0] !== "wrb.fr" || entry[1] !== APP_CONFIG_RPC_ID) {
          continue;
        }
        const rpcErr = entry[5];
        if (Array.isArray(rpcErr) && typeof rpcErr[0] === "number") {
          if (rpcErr[0] === 16) {
            return authResult(false, false, true, status, "rpc_unauthenticated");
          }
          return authResult(
            false,
            true,
            false,
            status,
            `rpc_error_${rpcErr[0]}`
          );
        }
        if (typeof entry[2] !== "string") {
          continue;
        }
        let config;
        try {
          config = JSON.parse(entry[2]);
        } catch {
          continue;
        }
        if (Array.isArray(config)) {
          if (config[30] === false) {
            return authResult(false, true, false, status, "unsupported_country");
          }
          if (config[31] === false) {
            return authResult(false, true, false, status, "age_restricted");
          }
          verifiedConfig = true;
        } else if (config !== null && typeof config === "object") {
          verifiedConfig = true;
        }
      }
    }
    if (!verifiedConfig) {
      return authResult(false, false, false, status, "missing_rpc_payload");
    }
    if (!isWorkspaceLocation(location.hostname, location.pathname)) {
      return authResult(false, true, false, status, "non_workspace_route");
    }
    return authResult(true, false, false, status, "ok");
  }
  async function checkAuth() {
    await waitForWizData();
    const host = (location.hostname || "").toLowerCase();
    const isFlowHost = host === "flow.google.com" || host === "labs.google" || host.endsWith(".labs.google");
    if (!isFlowHost) {
      return authResult(false, true, false, 0, "not_on_flow_host");
    }
    if (!isWorkspaceLocation(host, location.pathname)) {
      return authResult(false, true, false, 0, "non_workspace_route");
    }
    if (document.querySelector(SIGN_IN_SELECTOR)) {
      return authResult(false, true, false, 0, "sign_in_prompt");
    }
    const wiz = window.WIZ_global_data;
    if (wiz?.awbSEf !== true) {
      return authResult(false, true, false, 0, "wiz_signed_out");
    }
    const xsrfToken = typeof wiz.SNlM0e === "string" ? wiz.SNlM0e.trim() : "";
    if (!xsrfToken) {
      return authResult(false, true, false, 0, "missing_wiz_token");
    }
    const params = new URLSearchParams({
      rpcids: APP_CONFIG_RPC_ID,
      "source-path": location.pathname || "/",
      hl: "en",
      rt: "c"
    });
    if (typeof wiz.cfb2h === "string" && wiz.cfb2h.trim()) {
      params.set("bl", wiz.cfb2h.trim());
    }
    if (typeof wiz.FdrFJe === "string" && wiz.FdrFJe.trim()) {
      params.set("f.sid", wiz.FdrFJe.trim());
    }
    const reqPayload = JSON.stringify([
      [[APP_CONFIG_RPC_ID, "[]", null, "generic"]]
    ]);
    const body = `f.req=${encodeURIComponent(reqPayload)}&at=${encodeURIComponent(xsrfToken)}`;
    const prefix = resolveDataPrefix(wiz.eptZe);
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), PROBE_TIMEOUT_MS);
    try {
      const resp = await fetch(`${prefix}data/batchexecute?${params.toString()}`, {
        method: "POST",
        credentials: "include",
        signal: controller.signal,
        headers: {
          "Content-Type": "application/x-www-form-urlencoded;charset=UTF-8"
        },
        body
      });
      const text = await resp.text();
      if (resp.status === 401) {
        return authResult(false, false, true, resp.status, "http_401");
      }
      if (resp.status === 400 && /xsrf/i.test(text)) {
        return authResult(false, false, true, resp.status, "xsrf_expired");
      }
      if (resp.status !== 200) {
        return authResult(
          false,
          resp.status === 403,
          false,
          resp.status,
          `http_${resp.status}`
        );
      }
      return parseProbeEnvelope(text, resp.status);
    } catch (err) {
      const aborted = err instanceof DOMException && err.name === "AbortError" ? "probe_timeout" : "probe_network_error";
      return authResult(false, false, false, 0, aborted);
    } finally {
      clearTimeout(timer);
    }
  }

  // ts/read_store_snapshot.ts
  var ACCOUNT_CREDITS_RE = /(?:^|[^\w,])(\d[\d,]*)\s+(?:Google\s+Flow|Flow|AI)\s+credits?\b|\b(?:Google\s+Flow|Flow|AI)\s+credits?\s*[:–-]?\s*(\d[\d,]*)(?![\d,])/i;
  var COST_LABEL_SELECTOR = "flow-credit-cost-label, .credit-cost-label, .credit-cost-link";
  function findCreditsServiceInstance(ServiceClass) {
    const seen = /* @__PURE__ */ new Set();
    const checkObject = (candidate, depth) => {
      if (!candidate || typeof candidate !== "object" || candidate instanceof Node || seen.has(candidate)) {
        return null;
      }
      if (candidate instanceof ServiceClass) return candidate;
      if (depth <= 0) return null;
      seen.add(candidate);
      for (const key of Object.keys(candidate)) {
        const hit = checkObject(readOwn(candidate, key), depth - 1);
        if (hit) return hit;
      }
      return null;
    };
    const projectId = projectInRoute();
    const fromStore = checkObject(projectId ? currentProjectStore(projectId)?.service : void 0, 2);
    if (fromStore) return fromStore;
    const views = runtimeState.ngLViewMap;
    if (views instanceof Map) {
      for (const view of views.values()) {
        if (!Array.isArray(view)) continue;
        for (const slot of view) {
          const hit = checkObject(slot, 1);
          if (hit) return hit;
          const injector = readOwn(slot, "Ab") ?? slot;
          const getFn = readOwn(injector, "get");
          if (typeof getFn === "function") {
            try {
              const resolved = getFn.call(injector, ServiceClass, null);
              if (resolved && typeof resolved === "object" && resolved instanceof ServiceClass) {
                return resolved;
              }
            } catch {
            }
          }
        }
      }
    }
    return null;
  }
  function readMappedCredits() {
    const format = snapshotFormat()?.credits;
    if (!format) return null;
    const frontEnd = readOwn(window, "default_AiSandboxAngularFrontend");
    const ServiceClass = readOwn(frontEnd, format.service);
    if (typeof ServiceClass !== "function") return null;
    const instance = findCreditsServiceInstance(
      ServiceClass
    );
    if (!instance) return null;
    try {
      const totalFn = readOwn(instance, format.total);
      if (typeof totalFn === "function") {
        const total = totalFn.call(instance);
        if (typeof total === "number" && Number.isFinite(total) && total >= 0) {
          return Math.trunc(total);
        }
      }
      const query = readOwn(instance, format.query);
      const dataFn = readOwn(query, "data");
      if (typeof dataFn === "function") {
        const data = dataFn.call(query);
        const balanceFn = readOwn(data, format.balanceMethod);
        if (typeof balanceFn === "function") {
          const balance = balanceFn.call(data);
          if (typeof balance === "number" && Number.isFinite(balance) && balance >= 0) {
            return Math.trunc(balance);
          }
        }
      }
    } catch {
      return null;
    }
    return null;
  }
  function parseAccountCreditsText(raw) {
    if (!raw) return null;
    const cleaned = raw.replace(/\b(?:generate\s+for|generating\s+will\s+use)\s+\d[\d,]*\s+(?:(?:Google\s+Flow|AI|Flow)\s+)?credits?\b/gi, " ");
    const match = ACCOUNT_CREDITS_RE.exec(cleaned);
    if (!match) return null;
    const parsed = parseInt((match[1] || match[2]).replace(/,/g, ""), 10);
    return Number.isFinite(parsed) ? parsed : null;
  }
  function readDomAccountCredits() {
    const creditNodes = document.querySelectorAll(
      'header, nav, .cdk-overlay-container, [class*="credit"], [aria-label*="credit" i]'
    );
    for (const node of creditNodes) {
      if (node.matches?.(COST_LABEL_SELECTOR) || node.closest?.(COST_LABEL_SELECTOR)) {
        continue;
      }
      const ariaParsed = parseAccountCreditsText(node.getAttribute?.("aria-label") || "");
      if (ariaParsed !== null) return ariaParsed;
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      const parts = [];
      let textNode = walker.nextNode();
      while (textNode) {
        if (!textNode.parentElement?.closest(COST_LABEL_SELECTOR)) {
          const part = textNode.textContent?.trim();
          if (part) parts.push(part);
        }
        textNode = walker.nextNode();
      }
      const parsed = parseAccountCreditsText(parts.join(" "));
      if (parsed !== null) return parsed;
    }
    return null;
  }
  function normalizeVoiceVal(v) {
    if (v == null || v === "") return null;
    if (Array.isArray(v)) {
      return v.length > 0 ? normalizeVoiceVal(v[0]) : null;
    }
    if (typeof v === "object") {
      const obj = v;
      const raw = obj.title ?? obj.name ?? obj.voiceName ?? obj.voiceId ?? obj.id ?? null;
      return raw == null ? null : String(raw);
    }
    return String(v);
  }
  function readStoreSnapshot() {
    if (!activeProjectStoreFormat()) {
      clearStore();
      return { ok: false, error: "unsupported_front_end" };
    }
    const match = /\/project\/([^/?#]+)/.exec(location.pathname || "");
    const projectId = match ? match[1] : null;
    const helper = runtimeState.store;
    if (!helper) {
      return { ok: false, error: "store_not_bound" };
    }
    if (projectId && runtimeState.projectId && runtimeState.projectId !== projectId) {
      clearStore();
      return { ok: false, error: "project_mismatch" };
    }
    if (!helper.isCurrent() || runtimeState.routePath !== location.pathname) {
      clearStore();
      return { ok: false, error: "route_changed" };
    }
    if (!helper.isReady()) {
      return { ok: false, error: "store_loading" };
    }
    const tileMap2 = helper.getTileMap();
    if (!(tileMap2 instanceof Map)) {
      return { ok: false, error: "store_not_bound" };
    }
    const { assets, collections } = readStoreTiles(tileMap2);
    const titleEl = document.querySelector(
      'input[aria-label="Editable text"], .editable-text-input, [data-testid="project-title"]'
    );
    const rawTitle = titleEl ? (titleEl.value || titleEl.textContent || "").trim() : "";
    const docTitle = (document.title || "").replace(/\s*[-–|]\s*(?:Google\s*)?Flow\s*$/i, "").trim();
    const projectTitle = rawTitle || docTitle || null;
    const credits = readMappedCredits() ?? readDomAccountCredits();
    return { ok: true, projectId, projectTitle, credits, assets, collections };
  }
  function readStoreTiles(tileMap2) {
    const cols = /* @__PURE__ */ new Map();
    const counts = /* @__PURE__ */ new Map();
    const byId = /* @__PURE__ */ new Map();
    const sceneTiles = [];
    const rawList = [];
    const env = fifeEnv();
    const collectionType = snapshotFormat()?.tileTypes.collection ?? "COLLECTION";
    const isSignedUrlStr = (url) => {
      if (url === null) return false;
      try {
        return env.isSignedCdnHost(new URL(url));
      } catch {
        return false;
      }
    };
    const formatMediaError = (errVal) => {
      if (errVal == null || errVal === "") return null;
      if (typeof errVal === "string") return errVal;
      const msg = errVal.message;
      if (typeof msg === "string" && msg) {
        return msg;
      }
      try {
        return JSON.stringify(errVal);
      } catch {
        return String(errVal);
      }
    };
    const collectionIds = /* @__PURE__ */ new Set();
    for (const [id, rawTile] of tileMap2.entries()) {
      if (String(rawTile?.type ?? "").toUpperCase() === collectionType) {
        collectionIds.add(String(rawTile.id ?? id));
      }
    }
    const isCollectionId = (v) => collectionIds.has(v);
    for (const [id, rawTile] of tileMap2.entries()) {
      const t = legacyTile(rawTile);
      if (!t || isTrashedTile(t)) {
        continue;
      }
      const tid = String(t.id ?? id);
      const tname = String(t.displayName ?? "");
      const ttype = String(t.type ?? "IMAGE").toUpperCase();
      if (t.isPending === true && (ttype === collectionType || ttype === "SCENE")) {
        continue;
      }
      if (ttype === collectionType) {
        cols.set(tid, tname);
        if (!counts.has(tid)) counts.set(tid, 0);
        continue;
      }
      if (isNonAssetTileType(ttype)) {
        continue;
      }
      const cid = collectionIdOf(t, isCollectionId);
      if (cid) {
        counts.set(cid, (counts.get(cid) ?? 0) + 1);
      }
      const rawMime = String(t.Fb?.mimeType ?? t.fb?.mimeType ?? t.mimeType ?? "").toLowerCase();
      const baseKind = ttype === "VIDEO" ? "video" : ttype === "AUDIO" || ttype === "MUSIC" || ttype === "VOICE" || rawMime.startsWith("audio/") ? "audio" : ttype === "SCENE" ? "scene" : ttype === "CHARACTER" ? "character" : "image";
      if (baseKind === "scene") {
        sceneTiles.push(t);
      }
      const charMedia = baseKind === "character" ? characterLookMedia(t) : { url: null, primaryMediaId: null };
      const charFallbackUrl = charMedia.url;
      const charLookPrimaryMediaId = charMedia.primaryMediaId;
      const videoMediaUrl = baseKind === "video" ? readMediaUrl(t.Fb, true) || readMediaUrl(t, true) || readMediaUrl(t.fb, true) : null;
      const mediaStatus = String(t.Fb?.Zc ?? t.fb?.Zc ?? t.Zc ?? "").toLowerCase();
      const mediaError = formatMediaError(t.Fb?.nf ?? t.fb?.nf ?? t.nf);
      const mediaNotReady = mediaStatus === "pending" || mediaStatus === "scheduled" || mediaStatus === "failed" || mediaStatus === "canceled" || Boolean(t.Fb?.nf || t.fb?.nf || t.nf);
      const primaryMediaId = charLookPrimaryMediaId || t.primaryMediaId || t.Fb?.id || t.Fb?.mediaId || t.fb?.mediaId || t.mediaId || null;
      const cachedEntry = primaryMediaId ? runtimeState.mediaInfoCache.get(String(primaryMediaId)) : void 0;
      const kind = baseKind === "image" && cachedEntry?.media_kind === "audio" ? "audio" : baseKind;
      const cachedMediaUrl = asHttpOrDataUrl(cachedEntry?.url);
      const tileMediaUrl = baseKind === "character" && charLookPrimaryMediaId ? charFallbackUrl : videoMediaUrl || readMediaUrl(t.Fb) || readMediaUrl(t) || readMediaUrl(t.fb) || charFallbackUrl || null;
      const rawMediaUrl = isSignedUrlStr(tileMediaUrl) ? tileMediaUrl : isSignedUrlStr(cachedMediaUrl) ? cachedMediaUrl : tileMediaUrl || cachedMediaUrl || null;
      const mediaUrl = mediaNotReady ? null : rawMediaUrl;
      const bio = (ttype === "CHARACTER" ? characterPersonalityNotes(t) : null) ?? t.personalityNotes ?? t.Mv ?? t.description ?? t.Fb?.personalityNotes ?? t.Fb?.description ?? t.fb?.personalityNotes ?? t.fb?.description ?? null;
      const voiceRaw = (ttype === "CHARACTER" ? normalizeVoiceVal(characterVoice(t)) : null) ?? normalizeVoiceVal(t.voiceName) ?? normalizeVoiceVal(t.voiceId) ?? normalizeVoiceVal(t.voice) ?? normalizeVoiceVal(t.Vo) ?? normalizeVoiceVal(t.Fb?.voice) ?? normalizeVoiceVal(t.fb?.voice) ?? normalizeVoiceVal(t.audioReferences) ?? null;
      const { start: trimStart, end: trimEnd } = videoTrimBounds(t);
      const topEntry = {
        id: tid,
        name: tname,
        kind,
        prompt: t.Fb?.prompt ? String(t.Fb.prompt) : t.fb?.prompt ? String(t.fb.prompt) : t.prompt ? String(t.prompt) : null,
        url: mediaUrl ? normalizeFlowMediaUrl(String(mediaUrl), kind, env) : null,
        collection_id: cid,
        primary_media_id: primaryMediaId ? String(primaryMediaId) : null,
        personality_notes: bio == null ? null : String(bio),
        voice: voiceRaw != null ? voiceRaw : null,
        trim_start_seconds: trimStart,
        trim_end_seconds: trimEnd,
        media_status: mediaStatus || null,
        media_error: mediaError,
        width: typeof t.width === "number" ? t.width : typeof t.Fb?.width === "number" ? t.Fb.width : typeof t.Fb?.tc?.width === "number" ? t.Fb.tc.width : typeof t.tc?.width === "number" ? t.tc.width : null,
        height: typeof t.height === "number" ? t.height : typeof t.Fb?.height === "number" ? t.Fb.height : typeof t.Fb?.tc?.height === "number" ? t.Fb.tc.height : typeof t.tc?.height === "number" ? t.tc.height : null,
        duration: typeof t.durationSeconds === "number" ? t.durationSeconds : typeof t.duration === "number" ? t.duration : typeof t.Fb?.durationSeconds === "number" ? t.Fb.durationSeconds : typeof t.Fb?.duration === "number" ? t.Fb.duration : typeof t.Fb?.Lf === "number" ? t.Fb.Lf : typeof t.Lf === "number" ? t.Lf : null,
        created_at: createdIso(t) ?? (t.createTime ? String(t.createTime) : null)
      };
      rawList.push(topEntry);
      byId.set(tid, topEntry);
    }
    for (const st of sceneTiles) {
      const sceneCid = collectionIdOf(st, isCollectionId);
      const { clips, history } = sceneContents(st);
      const candidates = [];
      for (const clip of clips) {
        const wfId = clip?.workflowId ? String(clip.workflowId) : null;
        if (!wfId) continue;
        const hist = history.get(wfId);
        const primaryId = clip?.primaryMediaId ? String(clip.primaryMediaId) : null;
        const mObj = Array.isArray(hist) ? hist.find((x) => x && String(x.id || "") === primaryId) || hist[0] || null : null;
        candidates.push([wfId, clip, mObj]);
      }
      for (const [wfId, hist] of history) {
        const mObj = Array.isArray(hist) ? hist[0] || null : null;
        candidates.push([wfId, null, mObj]);
      }
      for (const [wfId, clip, rawMedia] of candidates) {
        if (!wfId) continue;
        const mObj = legacyMedia(rawMedia);
        const cObj = legacyMedia(clip);
        const mStatus = String(
          mObj?.Zc ?? cObj?.Zc ?? clip?.Zc ?? ""
        ).toLowerCase();
        const mError = formatMediaError(mObj?.nf ?? cObj?.nf ?? clip?.nf);
        const existing = byId.get(wfId);
        if (existing) {
          if (mStatus === "failed" || mStatus === "canceled" || mError) {
            if (existing.media_status !== "failed" && existing.media_status !== "canceled") {
              existing.media_status = mStatus || existing.media_status;
            }
            if (!existing.media_error && mError) {
              existing.media_error = mError;
            }
          }
          continue;
        }
        const mNotReady = mStatus === "pending" || mStatus === "scheduled" || mStatus === "failed" || mStatus === "canceled" || Boolean(mObj?.nf || cObj?.nf || clip?.nf);
        const clipPrimaryMediaId = clip?.primaryMediaId ? String(clip.primaryMediaId) : mObj?.id ? String(mObj.id) : null;
        const cachedClipVideoUrl = clipPrimaryMediaId ? asHttpOrDataUrl(
          runtimeState.mediaInfoCache.get(clipPrimaryMediaId)?.url
        ) : null;
        const tileClipUrl = readMediaUrl(mObj, true) || readMediaUrl(clip, true) || readMediaUrl(mObj) || readMediaUrl(clip) || null;
        const rawClipUrl = isSignedUrlStr(tileClipUrl) ? tileClipUrl : isSignedUrlStr(cachedClipVideoUrl) ? cachedClipVideoUrl : tileClipUrl || cachedClipVideoUrl || null;
        const clipUrl = mNotReady ? null : rawClipUrl;
        const trimFormat = snapshotFormat()?.trim;
        const readClip = (key) => {
          const value = key ? clip?.[key] : void 0;
          return typeof value === "number" ? value : null;
        };
        const readMedia = (key) => {
          const value = key ? mObj?.[key] : void 0;
          return typeof value === "number" ? value : null;
        };
        const trimStartVal = trimFormat ? readClip(trimFormat.clipStart) ?? readMedia(trimFormat.mediaStart) : typeof mObj?.Ac === "number" ? mObj.Ac : typeof mObj?.Cg === "number" ? mObj.Cg : typeof clip?.Mh === "number" ? clip.Mh : null;
        const trimEndVal = trimFormat ? readClip(trimFormat.clipEnd) ?? readMedia(trimFormat.mediaEnd) : typeof mObj?.Ic === "number" ? mObj.Ic : typeof mObj?.Rf === "number" ? mObj.Rf : typeof clip?.Eh === "number" ? clip.Eh : null;
        const durVal = trimFormat && readClip(trimFormat.clipDuration) !== null ? readClip(trimFormat.clipDuration) : typeof clip?.rc === "number" ? clip.rc : typeof mObj?.durationSeconds === "number" ? mObj.durationSeconds : typeof mObj?.duration === "number" ? mObj.duration : typeof mObj?.Lf === "number" ? mObj.Lf : null;
        const clipPrompt = mObj?.prompt ? String(mObj.prompt) : mObj?.inputs?.prompt ? String(mObj.inputs.prompt) : null;
        const clipCreated = createdIso(mObj) ?? createdIso(st);
        const sceneEntry = {
          id: wfId,
          name: String(mObj?.displayName || st.displayName || ""),
          kind: "video",
          prompt: clipPrompt,
          url: clipUrl ? normalizeFlowMediaUrl(String(clipUrl), "video", env) : null,
          collection_id: sceneCid,
          primary_media_id: clipPrimaryMediaId,
          personality_notes: null,
          voice: null,
          trim_start_seconds: trimStartVal,
          trim_end_seconds: trimEndVal,
          media_status: mStatus || null,
          media_error: mError,
          width: typeof mObj?.width === "number" ? mObj.width : typeof mObj?.tc?.width === "number" ? mObj.tc.width : null,
          height: typeof mObj?.height === "number" ? mObj.height : typeof mObj?.tc?.height === "number" ? mObj.tc.height : null,
          duration: durVal,
          created_at: clipCreated
        };
        rawList.push(sceneEntry);
        byId.set(wfId, sceneEntry);
      }
    }
    const assets = rawList.map((a) => ({
      ...a,
      collection_name: a.collection_id ? cols.get(a.collection_id) ?? null : null
    }));
    const collections = [];
    for (const [cid, cname] of cols.entries()) {
      collections.push({
        id: cid,
        name: cname,
        count: counts.get(cid) ?? 0
      });
    }
    return { assets, collections };
  }

  // ts/collection_ops.ts
  function available(tile) {
    return Boolean(tile && !tile.isPending && !isTrashedTile(tile));
  }
  function supportsMove(tile) {
    switch (tile.type) {
      case "IMAGE":
      case "VIDEO":
        return Boolean(tile.workflowId);
      case "SCENE":
      case "CHARACTER":
      case "TEXT_TILE":
        return true;
      default:
        return false;
    }
  }
  function movable(tile) {
    return available(tile) && supportsMove(tile);
  }
  function summarize(tiles) {
    const collections = /* @__PURE__ */ new Map();
    for (const [id, tile] of tiles) {
      if (available(tile) && tile.type === "COLLECTION") {
        collections.set(id, { id, name: tile.displayName ?? "", count: 0 });
      }
    }
    for (const tile of tiles.values()) {
      if (isTrashedTile(tile) || tile.type === "COLLECTION" || isNonAssetTileType(tile.type) || tile.type === "SCENE" && tile.isPending) continue;
      const id = parentCollectionId(tile);
      const parent = id === null ? void 0 : collections.get(id);
      if (parent) parent.count++;
    }
    return [...collections.values()];
  }
  function outcomeUnknown(store, stage, ids, collectionId) {
    return {
      ok: false,
      error: "outcome_unknown",
      project_id: store.projectId,
      stage,
      ids,
      collection_id: collectionId
    };
  }
  async function rename({ store, format }, id, name) {
    if (!readProjectStore(store)) return null;
    return mutateAndVerify(
      store,
      {
        type: "single_tile",
        [format.tileId]: id,
        [format.tileChange]: { type: "set_display_name", displayName: name }
      },
      (tiles) => {
        const tile = tiles.get(id);
        return available(tile) && tile.type === "COLLECTION" && tile.displayName === name;
      }
    );
  }
  async function create(writer, id, name) {
    const created = await mutateAndVerify(writer.store, { type: "create_collection", id }, (tiles) => {
      const tile = tiles.get(id);
      return available(tile) && tile.type === "COLLECTION" && parentCollectionId(tile) === null;
    });
    if (!created) return outcomeUnknown(writer.store, "create_collection", [id]);
    const named = created.get(id)?.displayName === name ? created : await rename(writer, id, name);
    if (!named) return outcomeUnknown(writer.store, "name_created_collection", [id]);
    return { ok: true, created: true, id, method: "mutation", collections: summarize(named) };
  }
  async function move({ store, format }, tiles, ids, target) {
    const destination = target === null ? void 0 : tiles.get(target);
    if (target !== null && (!available(destination) || destination.type !== "COLLECTION")) {
      return { ok: false, error: "collection_not_found" };
    }
    const found = [];
    const missing = [];
    for (const id of new Set(ids)) {
      const tile = tiles.get(id);
      if (movable(tile)) found.push(tile);
      else missing.push(id);
    }
    if (!found.length) return { ok: false, error: "no_matching_assets", missing };
    const moving = found.filter((tile) => parentCollectionId(tile) !== target);
    const after = moving.length === 0 ? tiles : await mutateAndVerify(
      store,
      moveRequest(format, target, moving),
      (fresh) => {
        if (target !== null) {
          const collection2 = fresh.get(target);
          if (!available(collection2) || collection2.type !== "COLLECTION") return false;
        }
        return found.every((asset) => {
          const tile = typeof asset.id === "string" ? fresh.get(asset.id) : void 0;
          return available(tile) && tile.type === asset.type && parentCollectionId(tile) === target;
        });
      }
    );
    if (!after) {
      return outcomeUnknown(store, "batch_move_to_collection", found.map((tile) => String(tile.id)), target);
    }
    const collection = target === null ? void 0 : summarize(after).find((item) => item.id === target);
    return {
      ok: true,
      ...target === null ? { removed: found.length } : { moved: found.length, collection },
      missing,
      confirmed: true,
      method: "batch_move_to_collection"
    };
  }
  function moveRequest(format, target, tiles) {
    return { type: "batch_move_to_collection", [format.moveTarget]: target ?? void 0, [format.moveTiles]: tiles };
  }
  function collectionMembers(tiles, id) {
    return [...tiles.values()].filter((tile) => parentCollectionId(tile) === id);
  }
  async function deleteCollection({ store, format }, id) {
    const deleteField = format.deleteCollections;
    if (!deleteField) return { ok: false, error: "collection_delete_unavailable", id, build: readBuildLabel() };
    const tiles = await refreshAfterUnknown(store);
    if (!tiles) return { ok: false, error: "collection_refresh_failed", project_id: store.projectId };
    const collection = tiles.get(id);
    if (!available(collection) || collection.type !== "COLLECTION") {
      return { ok: false, error: "collection_not_found", id };
    }
    const parent = parentCollectionId(collection);
    if (parent !== null && (parent === id || !available(tiles.get(parent)) || tiles.get(parent)?.type !== "COLLECTION")) {
      return { ok: false, error: "collection_parent_unavailable", id };
    }
    const members = collectionMembers(tiles, id);
    if (members.some((tile) => tile.isPending || tile.type !== "COLLECTION" && !supportsMove(tile))) {
      return { ok: false, error: "collection_members_unavailable", id };
    }
    const ids = members.map((tile) => String(tile.id));
    const moved = members.length ? await mutateAndVerify(store, moveRequest(format, parent, members), (fresh) => ids.every((memberId) => {
      const member = fresh.get(memberId);
      return member !== void 0 && parentCollectionId(member) === parent;
    })) : tiles;
    if (!moved) return outcomeUnknown(store, "move_collection_members", ids, parent);
    if (collectionMembers(moved, id).length) {
      return { ok: false, error: "collection_not_empty", id, moved_ids: ids };
    }
    const after = await mutateAndVerify(
      store,
      { type: "batch_delete_tiles", [deleteField]: [id] },
      (fresh) => !fresh.has(id) && collectionMembers(fresh, id).length === 0
    );
    if (!after) return outcomeUnknown(store, "delete_collection", [id]);
    return { ok: true, deleted: true, id, moved_ids: ids, method: "mutation", collections: summarize(after) };
  }
  async function collectionOps(projectId, session2, request) {
    const store = projectStore(projectId, session2);
    let tiles = store && readProjectStore(store);
    if (!store || !tiles) return { ok: false, error: "collection_project_changed" };
    if (projectsToRefresh.has(projectId) && request.action !== "delete") {
      if (projectMutationPending) return { ok: false, error: "collection_mutation_pending" };
      tiles = await refreshAfterUnknown(store);
      if (!tiles) return { ok: false, error: "collection_refresh_failed", project_id: projectId };
    }
    switch (request.action) {
      case "list":
        return { ok: true, collections: summarize(tiles) };
      case "assets":
        return { ok: true, assets: readStoreTiles(tiles).assets, collections: summarize(tiles) };
      case "inspect":
        return { ok: true, collection: tiles.get(request.id)?.type === "COLLECTION" };
      case "check_assets":
        return request.ids.some((id) => movable(tiles.get(id))) ? { ok: true } : { ok: false, error: "no_matching_assets", missing: request.ids };
    }
    const support = collectionWriteCompatibility();
    if (!support.ok) return support;
    if (projectMutationPending) return { ok: false, error: "collection_mutation_pending" };
    const writer = { store, format: support.format };
    switch (request.action) {
      case "delete":
        return deleteCollection(writer, request.id);
      case "create":
        return create(writer, request.id, request.name);
      case "rename": {
        const tile = tiles.get(request.id);
        if (!available(tile) || tile.type !== "COLLECTION") {
          return { ok: false, error: "collection_not_found", id: request.id };
        }
        const after = tile.displayName === request.name ? tiles : await rename(writer, request.id, request.name);
        return after ? { ok: true, method: "mutation", collections: summarize(after) } : outcomeUnknown(store, "rename_collection", [request.id]);
      }
      case "move":
        return move(writer, tiles, request.ids, request.target);
    }
  }

  // ts/discover_store.ts
  var STORE_HOST_SELECTORS = [
    "flow-project-shell",
    "flow-project-page",
    "flow-character-edit-page",
    "flow-character-edit-header",
    "flow-character-form",
    "flow-character-preview-panel",
    "flow-character-image-preview",
    "flow-edit-character-footer",
    "flow-character-header",
    "flow-editor-dispatcher",
    "flow-editor-page",
    "flow-scene-builder",
    "flow-scene-timeline",
    "flow-grid-tile-container",
    'button[aria-label="Settings trigger"]',
    "[mattooltip]",
    "button[aria-label]",
    "aisandbox-root",
    "app-root",
    "header",
    "main"
  ];
  function scanDomStore(projectId) {
    const seen = /* @__PURE__ */ new Set();
    const candidates = [];
    const collectFromElement = (el) => {
      let view = resolveLView(el);
      for (let depth = 0; depth < 6 && Array.isArray(view); depth += 1) {
        candidates.push(...findProjectStoreInView(view, projectId, seen));
        view = Array.isArray(view[3]) ? view[3] : Array.isArray(view[15]) ? view[15] : null;
      }
    };
    for (const el of document.querySelectorAll(STORE_HOST_SELECTORS.join(", "))) {
      let cur = el;
      for (let steps = 0; cur && steps < 12; steps += 1) {
        collectFromElement(cur);
        cur = cur.parentElement;
      }
    }
    if (!candidates.length) {
      const allElements = document.querySelectorAll("*");
      const limit = Math.min(allElements.length, 600);
      for (let i = 0; i < limit; i += 1) {
        collectFromElement(allElements[i]);
      }
    }
    return selectProjectStoreCandidate(candidates) ?? null;
  }
  async function ensureLViewMap() {
    if (runtimeState.ngLViewMap instanceof Map) return;
    await withLViewMapCapture(async () => {
      const targets = Array.from(
        document.querySelectorAll(
          "[mattooltip], [cdkoverlayorigin], button[aria-label], flow-prompt-box, flow-project-page, flow-scene-builder, flow-character-edit-page"
        )
      );
      const visible = targets.filter((el) => el.getClientRects().length > 0);
      await hoverProbe((visible.length > 0 ? visible : targets).slice(0, 12), 25);
    });
  }
  async function captureStoreDuring(projectId, allMaps, probe) {
    const seenViews = /* @__PURE__ */ new Set();
    await withLViewMapCapture(probe, (map, value) => {
      allMaps.add(map);
      if (Array.isArray(value)) seenViews.add(value);
    });
    const seen = /* @__PURE__ */ new Set();
    const candidates = [];
    for (const view of seenViews) {
      candidates.push(...findProjectStoreInView(view, projectId, seen));
    }
    for (const map of allMaps) {
      if (!(runtimeState.ngLViewMap instanceof Map) && isNgLViewMap(map)) {
        runtimeState.ngLViewMap = map;
      }
      try {
        for (const value of map.values()) {
          candidates.push(...findProjectStoreInView(value, projectId, seen));
        }
      } catch {
      }
    }
    return selectProjectStoreCandidate(candidates) ?? null;
  }
  async function discoverStore() {
    if (!activeProjectStoreFormat()) {
      clearProjectStore();
      return { bound: false, newlyDiscovered: false, error: "unsupported_front_end" };
    }
    const projectId = projectInRoute();
    if (!projectId) {
      clearProjectStore();
      return { bound: false, newlyDiscovered: false, error: "not_in_project" };
    }
    const existing = currentProjectStore(projectId);
    if (existing) {
      runtimeState.routePath = location.pathname;
      return { bound: true, newlyDiscovered: false };
    }
    clearProjectStore();
    let found = scanDomStore(projectId);
    if (found) {
      await ensureLViewMap();
      if (!isCurrent(found)) found = scanDomStore(projectId);
      if (found) {
        installProjectStore(found);
        return { bound: true, newlyDiscovered: true };
      }
    }
    const allMaps = /* @__PURE__ */ new Set();
    if (runtimeState.ngLViewMap instanceof Map) {
      allMaps.add(runtimeState.ngLViewMap);
    }
    for (const selector of STORE_HOST_SELECTORS) {
      if (found) break;
      const targets = document.querySelectorAll(selector);
      if (targets.length === 0) continue;
      found = await captureStoreDuring(projectId, allMaps, async () => {
        await hoverProbe(Array.from(targets).slice(0, 6), 25);
      });
      if (!found) found = scanDomStore(projectId);
    }
    if (!found) {
      const scroller = document.querySelector(".page-container, cdk-virtual-scroll-viewport");
      if (scroller) {
        const prev = scroller.scrollTop;
        found = await captureStoreDuring(projectId, allMaps, async () => {
          scroller.scrollTop = Math.min(scroller.scrollHeight, prev + 200);
          scroller.dispatchEvent(new Event("scroll"));
          await delay(50);
          scroller.scrollTop = prev;
          scroller.dispatchEvent(new Event("scroll"));
          await delay(50);
        });
      }
    }
    if (found) {
      await ensureLViewMap();
      if (!isCurrent(found)) found = scanDomStore(projectId);
      if (found) {
        installProjectStore(found);
        return { bound: true, newlyDiscovered: true };
      }
    }
    return { bound: false, newlyDiscovered: false };
  }

  // ts/fetch_media.ts
  var MEDIA_CHUNK_BYTES = 262144;
  var MAX_MEDIA_READERS = 2;
  var MEDIA_IDLE_MS = 3e4;
  var MEDIA_TOTAL_MS = 12e4;
  var readers = /* @__PURE__ */ new Map();
  var openingReaders = 0;
  function mediaReadCount() {
    return readers.size + openingReaders;
  }
  async function closeMediaRead(id) {
    const state = readers.get(id);
    if (!state) return;
    readers.delete(id);
    clearTimeout(state.timer);
    state.controller.abort();
    try {
      await state.reader.cancel();
    } catch {
    } finally {
      state.reader.releaseLock();
    }
  }
  function touchMediaRead(id, state) {
    clearTimeout(state.timer);
    const remaining = Math.max(0, state.deadline - Date.now());
    state.timer = setTimeout(() => {
      void closeMediaRead(id);
    }, Math.min(MEDIA_IDLE_MS, remaining));
  }
  function checkMediaType(contentType, expectedKind) {
    if (!contentType) return;
    if (/^\s*(?:text\/|application\/(?:json|xml|dash\+xml|xhtml\+xml|vnd\.apple\.mpegurl|x-mpegurl)|audio\/mpegurl)\b/i.test(contentType)) {
      throw new Error(`[media_kind_mismatch] Media URL returned non-media content-type: ${contentType}`);
    }
    const kind = String(expectedKind).toLowerCase();
    if (kind === "video" && /^\s*(?:image|audio)\//i.test(contentType) || kind === "audio" && /^\s*(?:image|video)\//i.test(contentType) || (kind === "image" || kind === "character") && /^\s*(?:video|audio)\//i.test(contentType)) {
      throw new Error(`[media_kind_mismatch] Media URL returned the wrong content-type: ${contentType}`);
    }
  }
  async function openMediaResponse(u, signal) {
    const parsed = new URL(u, location.href);
    const isDirectScheme = parsed.protocol === "data:" || parsed.protocol === "blob:";
    const isSignedCdn = fifeEnv().isSignedCdnHost(parsed);
    const modes = isSignedCdn || isDirectScheme ? ["omit"] : parsed.origin === location.origin ? ["same-origin", "include"] : ["include", "omit"];
    let lastError = new Error("Media fetch failed");
    for (const credentials of modes) {
      signal.throwIfAborted();
      try {
        const response = await fetch(u, {
          credentials,
          signal,
          ...isSignedCdn ? { referrerPolicy: "no-referrer" } : {}
        });
        if (response.ok) return response;
        await response.body?.cancel();
        lastError = new Error(`HTTP ${response.status}`);
      } catch (error) {
        lastError = error;
      }
    }
    throw lastError instanceof Error ? lastError : new Error(String(lastError));
  }
  async function beginMediaRead(u, expectedKind, limit) {
    if (!Number.isSafeInteger(limit) || limit <= 0) throw new Error("Invalid media byte limit");
    if (mediaReadCount() >= MAX_MEDIA_READERS) throw new Error("Browser media transfer limit reached");
    openingReaders++;
    const controller = new AbortController();
    const deadline = Date.now() + MEDIA_TOTAL_MS;
    const timer = setTimeout(() => controller.abort(), MEDIA_IDLE_MS);
    try {
      const response = await openMediaResponse(u, controller.signal);
      const contentType = response.headers.get("content-type");
      checkMediaType(contentType, expectedKind);
      const length = Number(response.headers.get("content-length"));
      if (Number.isFinite(length) && length > limit) throw new Error("[download_limit] Media exceeds the byte limit");
      if (!response.body) throw new Error("Media response has no body");
      const id = crypto.randomUUID();
      const state = {
        controller,
        reader: response.body.getReader({ mode: "byob" }),
        limit,
        size: 0,
        deadline,
        timer,
        reading: false
      };
      readers.set(id, state);
      touchMediaRead(id, state);
      return { id, contentType, disposition: response.headers.get("content-disposition") };
    } catch (error) {
      clearTimeout(timer);
      controller.abort();
      throw error;
    } finally {
      openingReaders--;
    }
  }
  async function readMediaChunk(id) {
    const state = readers.get(id);
    if (!state) throw new Error("Media transfer is closed or expired");
    if (state.reading) throw new Error("Media transfer already has an active read");
    state.reading = true;
    touchMediaRead(id, state);
    try {
      state.controller.signal.throwIfAborted();
      if (Date.now() >= state.deadline) throw new Error("Media transfer exceeded its time limit");
      const { value, done } = await state.reader.read(new Uint8Array(MEDIA_CHUNK_BYTES));
      state.controller.signal.throwIfAborted();
      const bytes = value ?? new Uint8Array();
      state.size += bytes.byteLength;
      if (state.size > state.limit) throw new Error("[download_limit] Media exceeds the byte limit");
      const parts = [];
      for (let offset = 0; offset < bytes.byteLength; offset += 16384) {
        parts.push(String.fromCharCode(...bytes.subarray(offset, offset + 16384)));
      }
      const result = { b64: btoa(parts.join("")), eof: done, size: state.size };
      if (done) await closeMediaRead(id);
      else touchMediaRead(id, state);
      return result;
    } catch (error) {
      await closeMediaRead(id);
      throw error;
    } finally {
      state.reading = false;
    }
  }

  // ts/open_edit_asset.ts
  async function openEditAsset(assetId, mediaUrl, primaryMediaId) {
    const idStr = String(assetId || "").trim();
    const candidateIds = Array.from(
      new Set([idStr, String(primaryMediaId || "").trim()].filter(Boolean))
    );
    function findVisibleTextbox() {
      const candidates = Array.from(
        document.querySelectorAll(
          '.ProseMirror[contenteditable="true"], [role="textbox"][contenteditable="true"], textarea'
        )
      );
      return candidates.find(
        (el) => el.getClientRects().length > 0 && !isDisabledProp(el)
      ) || null;
    }
    const pm = /\/project\/([^/?#]+)/.exec(location.pathname || "");
    const pid = pm ? pm[1] : null;
    const router = pid && candidateIds.length > 0 ? findRouter() : null;
    if (router && pid && candidateIds.length > 0) {
      let viewKind = null;
      for (const candId of candidateIds) {
        await navigateSpa(router, ["/project", pid, "edit", candId]);
        for (let i = 0; i < 60; i += 1) {
          const onRoute = (location.pathname || "").includes("/edit/");
          const edPage = document.querySelector("flow-editor-page");
          const sbPage = document.querySelector("flow-scene-builder");
          if (onRoute && (edPage || sbPage)) {
            viewKind = sbPage ? "scene_builder" : "editor_page";
            break;
          }
          await delay(100);
        }
        if (viewKind) break;
      }
      if (viewKind) {
        for (let i = 0; i < 25; i += 1) {
          if (findVisibleTextbox()) break;
          await delay(100);
        }
        if (viewKind === "scene_builder" && !findVisibleTextbox()) {
          const sb = document.querySelector("flow-scene-builder") || document;
          const clip = sb.querySelector(
            '[class*="clip"], [data-testid*="clip"], video'
          );
          if (clip instanceof HTMLElement) {
            clip.click();
            await delay(200);
          }
          if (!findVisibleTextbox()) {
            const editTrigger = Array.from(
              sb.querySelectorAll('button, [role="button"], [role="tab"]')
            ).find((b) => {
              if (!isVisibleEnabled(b)) return false;
              const lbl = (b.getAttribute("aria-label") || elText(b) || b.getAttribute("title") || "").trim();
              if (/done editing|delete|split|download/i.test(lbl)) return false;
              return /^(?:edit(?:\s+(?:clip|video))?)$/i.test(lbl);
            });
            if (editTrigger) {
              editTrigger.click();
              await delay(300);
            }
          }
        }
        for (let i = 0; i < 20; i += 1) {
          if (findVisibleTextbox()) break;
          await delay(100);
        }
        clearStore();
        return {
          opened: true,
          method: "spa_router",
          view: viewKind,
          has_textbox: Boolean(findVisibleTextbox())
        };
      }
    }
    function mentionsAsset(el) {
      if (!el) return false;
      if (mediaUrl) {
        const media = el.querySelectorAll("img[src], video[src], source[src]");
        for (const m of media) {
          const src = m.getAttribute("src") || "";
          if (src && (src === mediaUrl || mediaUrl.includes(src) || src.includes(mediaUrl))) {
            return true;
          }
        }
      }
      const ng = el.__ngContext__;
      if (Array.isArray(ng)) {
        for (let i = 0; i < ng.length; i++) {
          const item = ng[i];
          if (item && typeof item === "object" && String(readOwn(item, "id") || readOwn(item, "workflowId") || "") === idStr) {
            return true;
          }
        }
      }
      return false;
    }
    const tiles = Array.from(
      document.querySelectorAll(
        'flow-grid-tile-container, [data-testid*="tile"], [class*="tile"]'
      )
    );
    const tile = tiles.find(mentionsAsset) || null;
    if (tile) {
      tile.scrollIntoView({ block: "center" });
      await delay(100);
      const r = tile.getBoundingClientRect();
      tile.dispatchEvent(
        new PointerEvent("pointerenter", {
          bubbles: false,
          clientX: r.left + r.width / 2,
          clientY: r.top + r.height / 2
        })
      );
      tile.dispatchEvent(
        new MouseEvent("mouseenter", {
          bubbles: false,
          clientX: r.left + r.width / 2,
          clientY: r.top + r.height / 2
        })
      );
      await delay(150);
      for (const scope of [tile, document]) {
        const btns = Array.from(
          scope.querySelectorAll('button, a, [role="button"], [role="menuitem"]')
        );
        const editBtn = btns.find((el) => {
          if (!isVisibleEnabled(el)) return false;
          const txt = (el.getAttribute("aria-label") || elText(el) || el.getAttribute("title") || "").trim();
          return /\b(?:edit|modify|reframe|inpaint)\b/i.test(txt);
        });
        if (editBtn) {
          editBtn.click();
          await delay(300);
          return { opened: true, method: "ui_edit" };
        }
      }
    }
    if (pid && idStr) {
      return {
        opened: false,
        edit_url: buildProjectUrl(pid, ["edit", idStr]),
        method: "route_fallback_needed"
      };
    }
    return { opened: false, method: "none" };
  }

  // ts/page_view.ts
  function currentView() {
    const path = location.pathname || "";
    const m = /\/project\/([^/?#]+)(?:\/([^/?#]+)(?:\/([^/?#]+))?)?\/?$/.exec(path);
    if (!m) return { projectId: null, grid: false, collection: null };
    if (!m[2]) return { projectId: m[1], grid: true, collection: null };
    if (m[2] === "collection" && m[3]) return { projectId: m[1], grid: true, collection: m[3] };
    return { projectId: m[1], grid: false, collection: null };
  }
  function readView() {
    return { ok: true, ...currentView() };
  }
  async function openView(collection) {
    const view = currentView();
    if (!view.projectId || !view.grid) return { ok: false, error: "not_on_grid_route" };
    const want = collection || null;
    if (view.collection === want) return { ok: true, changed: false };
    const router = findRouter();
    if (!router) return { ok: false, error: "router_not_found" };
    const commands = want ? ["/project", view.projectId, "collection", want] : ["/project", view.projectId];
    await navigateSpa(router, commands);
    for (let i = 0; i < 50; i++) {
      await delay(100);
      const now = currentView();
      if (now.grid && now.collection === want) {
        clearStore();
        await delay(600);
        return { ok: true, changed: true };
      }
    }
    return { ok: false, error: "route_did_not_change" };
  }
  function isRendered(el) {
    return el.getClientRects().length > 0;
  }
  function renameControl() {
    const host = Array.from(document.querySelectorAll('[aria-label="Rename tile"]')).find(isRendered);
    const input = host?.querySelector("input");
    return input instanceof HTMLInputElement ? input : null;
  }
  function selectText() {
    const el = renameControl();
    if (!el) return { ok: false, error: "text_control_not_found" };
    const focused = document.activeElement === el;
    if (focused) el.select();
    return { ok: true, focused, value: el.value };
  }
  function readText() {
    const el = renameControl();
    if (!el) return { ok: false, error: "text_control_not_found" };
    return { ok: true, value: el.value };
  }

  // ts/tile_dom.ts
  function mediaIdsOf(raw) {
    const t = legacyTile(raw);
    if (!t) return [];
    const ids = [t.primaryMediaId, t.Fb?.id, t.Fb?.mediaId, t.mediaId];
    return Array.from(
      new Set(
        ids.filter((v) => v !== void 0 && v !== null && v !== "").map(String)
      )
    );
  }
  function mediaIsShared(tileMap2, id, mediaIds) {
    for (const [otherId, other] of tileMap2.entries()) {
      if (otherId === id) continue;
      if (mediaIdsOf(other).some((m) => mediaIds.includes(m))) return true;
    }
    return false;
  }
  function findContainers(mediaIds) {
    const found = /* @__PURE__ */ new Set();
    for (const el of Array.from(document.querySelectorAll("[data-media-id]"))) {
      if (!mediaIds.includes(el.getAttribute("data-media-id") || "")) continue;
      const container = el.closest("flow-grid-tile-container");
      if (container) found.add(container);
    }
    return Array.from(found);
  }
  function centerOf(el) {
    const r = el.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  }
  function scrollsVertically(el) {
    if (el.scrollHeight <= el.clientHeight + 10) return false;
    const overflow = getComputedStyle(el).overflowY;
    return overflow === "auto" || overflow === "scroll";
  }
  function findScroller() {
    const tile = document.querySelector("flow-grid-tile-container");
    for (let el = tile?.parentElement ?? null; el; el = el.parentElement) {
      if (scrollsVertically(el)) return el;
    }
    let best = null;
    let bestArea = 0;
    for (const el of Array.from(document.querySelectorAll("*"))) {
      const area = el.clientWidth * el.clientHeight;
      if (area > bestArea && scrollsVertically(el)) {
        best = el;
        bestArea = area;
      }
    }
    return best;
  }
  async function locateContainer(find) {
    let container = find()[0];
    const scroller = findScroller();
    if (!container && scroller) {
      scroller.scrollTop = 0;
      await delay(250);
      container = find()[0];
      for (let i = 0; i < 80 && !container; i++) {
        const before = scroller.scrollTop;
        scroller.scrollTop = before + Math.max(200, scroller.clientHeight * 0.8);
        await delay(200);
        container = find()[0];
        if (scroller.scrollTop === before) break;
      }
    }
    if (!container) return { ok: false, error: "tile_not_rendered" };
    container.scrollIntoView({ block: "center" });
    await delay(300);
    const rendered = find();
    if (rendered.length > 1) return { ok: false, error: "tile_ambiguous" };
    container = rendered[0] ?? container;
    const menu = container.querySelector('button[aria-label="More options"]');
    return {
      ok: true,
      tile: centerOf(container),
      menu: menu ? centerOf(menu) : null
    };
  }
  async function locateTile(id) {
    const tileMap2 = runtimeState.store?.getTileMap?.();
    if (!(tileMap2 instanceof Map)) return { ok: false, error: "store_not_bound" };
    const mediaIds = mediaIdsOf(tileMap2.get(id));
    if (mediaIds.length === 0) return { ok: false, error: "tile_media_id_unknown" };
    if (mediaIsShared(tileMap2, id, mediaIds)) {
      return { ok: false, error: "tile_media_ambiguous" };
    }
    return locateContainer(() => findContainers(mediaIds));
  }
  function tileState(id) {
    const tileMap2 = runtimeState.store?.getTileMap?.();
    if (!(tileMap2 instanceof Map)) return { ok: false, error: "store_not_bound" };
    const t = tileMap2.get(id);
    if (!t) return { ok: true, state: "gone" };
    const isCollectionId = (v) => String(tileMap2.get(v)?.type || "").toUpperCase() === "COLLECTION";
    return {
      ok: true,
      state: isTrashedTile(t) ? "trashed" : "present",
      name: String(t.displayName ?? ""),
      collection: collectionIdOf(t, isCollectionId)
    };
  }
  async function tileDomOp(req) {
    const action = String(req?.action || "");
    const id = String(req?.id || "");
    if (action === "locate") return locateTile(id);
    if (action === "state") return tileState(id);
    if (action === "view") return readView();
    if (action === "open_view") return openView(id);
    if (action === "text_select") return selectText();
    if (action === "text_value") return readText();
    if (action === "dismiss") {
      await dismissOverlay();
      return { ok: true };
    }
    return { ok: false, error: `unknown_tile_dom_op:${action}` };
  }

  // ts/locate.ts
  function isRendered2(el) {
    return el.offsetParent !== null;
  }
  function findControl(req) {
    if (req.by === "aria-label") {
      return Array.from(document.querySelectorAll("button")).find(
        (b) => b.getAttribute("aria-label") === req.name && isRendered2(b)
      ) ?? null;
    }
    const want = req.name.trim().toLowerCase();
    const textOf = (e) => (e.innerText || "").trim().replace(/\s+/g, " ").toLowerCase();
    if (req.by === "menuitem") {
      return Array.from(
        document.querySelectorAll('[role="menuitem"]')
      ).find((e) => {
        const text = textOf(e);
        return isRendered2(e) && (text === want || text.endsWith(` ${want}`));
      }) ?? null;
    }
    return Array.from(
      document.querySelectorAll('[role="menuitem"], button')
    ).find((e) => isRendered2(e) && textOf(e) === want) ?? null;
  }
  function locatePoint(req) {
    const el = findControl(req);
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  }

  // ts/project_nav.ts
  async function openProjectsTab() {
    if (document.querySelector('flow-projects-grid, button.projects-grid-new-project-button, a[href*="/project/"]')) return;
    const pill = Array.from(document.querySelectorAll('button.home-tab-pill, button, a, [role="tab"]')).find(
      (el) => isVisibleEnabled(el) && /^(?:grid_view\s*)?projects$/i.test(elText(el).replace(/\s+/g, " ").trim())
    );
    if (!pill) return;
    pill.click();
    for (let i = 0; i < 20 && !document.querySelector('flow-projects-grid, button.projects-grid-new-project-button'); i++)
      await new Promise((r) => setTimeout(r, 200));
  }
  async function projectNav(action) {
    if (action === "enter_existing" || action === "click_new_project") await openProjectsTab();
    if (action === "enter_existing") {
      const links = Array.from(document.querySelectorAll('a[href*="/project/"]'));
      const a = links.find(isVisibleEnabled);
      if (a) {
        a.click();
        return "clicked_link";
      }
      const cards = Array.from(
        document.querySelectorAll(
          'flow-project-card, [class*="project-card"], [data-testid*="project"]'
        )
      );
      const card = cards.find(isVisibleEnabled);
      if (card) {
        card.click();
        return "clicked_card";
      }
      return "none";
    }
    if (action === "has_workspace") {
      return Boolean(
        document.querySelector(
          'flow-grid-tile-container, textarea, [role="textbox"][contenteditable="true"], button.library-expand-button'
        )
      );
    }
    if (action === "first_tile_center") {
      const t = document.querySelector("flow-grid-tile-container");
      if (!t) return null;
      const r = t.getBoundingClientRect();
      if (!r || r.width <= 0 || r.height <= 0) return null;
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    }
    if (action === "click_new_project") {
      if (document.querySelector("flow-loading-page, .projects-loading-container") && !document.querySelector(
        "button.projects-grid-new-project-button, button.new-project-button"
      )) {
        return false;
      }
      const direct = Array.from(
        document.querySelectorAll(
          "button.projects-grid-new-project-button, button.new-project-button"
        )
      );
      const candidates = [
        ...direct,
        ...Array.from(document.querySelectorAll('button, a, [role="button"]'))
      ];
      const seen = /* @__PURE__ */ new Set();
      const b = candidates.find((el) => {
        if (!el || seen.has(el)) return false;
        seen.add(el);
        if (!isVisibleEnabled(el)) return false;
        if (el.closest("[inert]")) return false;
        if (el.classList.contains("projects-grid-new-project-button") || el.classList.contains("new-project-button")) {
          return true;
        }
        const aria = (el.getAttribute("aria-label") || "").trim();
        if (/^(?:\+\s*|add\s*)?new project$/i.test(aria)) return true;
        const text = elText(el);
        return /\bnew project\b/i.test(text);
      });
      if (b) {
        b.scrollIntoView({ block: "center", inline: "nearest" });
        b.click();
        return true;
      }
      return false;
    }
    if (action === "exit_subroute") {
      const activeProject = () => /\/project\/([^/?#]+)/.exec(location.pathname || "")?.[1];
      const pid = activeProject();
      if (!pid) return { ok: false, exited: false, method: "none" };
      const workspace = buildProjectUrl(pid);
      const isOriginalProject = () => activeProject() === pid && buildProjectUrl(pid) === workspace;
      const isSubRoute = () => /\/project\/[^/?#]+\/(?:character|scene|edit|chat|tools?|create-tool|trash|collection\/[^/?#]+\/character)(?:\/|$)/.test(
        location.pathname || ""
      );
      if (!isSubRoute()) {
        return { ok: true, exited: true, method: "already_root" };
      }
      const direct = Array.from(
        document.querySelectorAll(
          'button[aria-label="Done editing scene"], button[aria-label="Done editing"], flow-character-edit-header .back-button, flow-applet-view-header button[aria-label="Back"], button[aria-label="Back button to go to previous page"], flow-navigation-header .back-button:not([aria-label="Home"]), button[aria-label="Go back"]'
        )
      ).find(isVisibleEnabled);
      let clicked = false;
      if (direct) {
        const inner = direct.tagName === "BUTTON" ? null : direct.querySelector("button");
        (isVisibleEnabled(inner) ? inner : direct).click();
        clicked = true;
      } else {
        const hit = Array.from(
          document.querySelectorAll('button, [role="button"]')
        ).find((el) => {
          if (!isVisibleEnabled(el)) return false;
          const aria = (el.getAttribute("aria-label") || "").trim();
          const txt = elText(el);
          return /^(?:done(?: editing(?: scene)?)?|go back|back button to go to previous page)$/i.test(
            aria
          ) || /^(?:done(?: editing(?: scene)?)?)$/i.test(txt);
        });
        if (hit) {
          hit.click();
          clicked = true;
        }
      }
      if (clicked) {
        for (let i = 0; i < 25; i++) {
          await delay(100);
          if (!isOriginalProject()) break;
          if (!isSubRoute()) {
            clearStore();
            return { ok: true, exited: true, method: "ui_done" };
          }
        }
      }
      const router = isOriginalProject() ? findRouter() : null;
      if (router) {
        await navigateSpa(router, ["/project", pid]);
        for (let i = 0; i < 25; i++) {
          await delay(100);
          if (!isOriginalProject()) break;
          if (!isSubRoute()) {
            clearStore();
            return { ok: true, exited: true, method: "spa_router" };
          }
        }
      }
      return { ok: false, exited: false, method: "none" };
    }
    return { ok: false, error: `unknown_project_nav_action:${action}` };
  }

  // ts/projects_ops.ts
  async function projectsOp(req) {
    const UUID_RE = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/i;
    function extractIdFromObject(obj, depth, seen) {
      if (!obj || typeof obj !== "object" || depth > 4 || seen.has(obj)) {
        return null;
      }
      seen.add(obj);
      for (const k of ["projectId", "id", "uuid", "workflowId"]) {
        const val = readOwn(obj, k);
        if (typeof val === "string") {
          const hit = UUID_RE.exec(val);
          if (hit) return hit[0];
        }
      }
      if (Array.isArray(obj)) {
        for (let i = 0; i < Math.min(obj.length, 25); i++) {
          const hit = extractIdFromObject(obj[i], depth + 1, seen);
          if (hit) return hit;
        }
      } else {
        for (const k of Object.keys(obj).slice(0, 25)) {
          if (k === "parent" || k === "ownerDocument" || k === "window") continue;
          const hit = extractIdFromObject(readOwn(obj, k), depth + 1, seen);
          if (hit) return hit;
        }
      }
      return null;
    }
    async function scanCards() {
      let lastCount = -1;
      let stableTicks = 0;
      for (let i = 0; i < 60; i++) {
        const loading = Boolean(
          document.querySelector(
            "flow-loading-page, .projects-loading-container"
          )
        );
        const hasCreateBtn = Boolean(
          document.querySelector(
            "button.projects-grid-new-project-button, button.new-project-button"
          )
        );
        const cnt = document.querySelectorAll(
          'flow-project-card, a[href*="/project/"]'
        ).length;
        if (cnt > 0 && cnt === lastCount) {
          stableTicks++;
          if (stableTicks >= 3) break;
        } else if (!loading && hasCreateBtn && cnt === 0) {
          stableTicks++;
          if (stableTicks >= 3) break;
        } else {
          lastCount = cnt;
          stableTicks = 0;
        }
        await delay(150);
      }
      const seenMaps = /* @__PURE__ */ new Set();
      await withMapCapture((map, _key, _value, write) => {
        if (!write) seenMaps.add(map);
      }, async () => {
        const cards2 = Array.from(document.querySelectorAll("flow-project-card"));
        for (const card of cards2.slice(0, 50)) {
          const r = card.getBoundingClientRect();
          card.dispatchEvent(
            new PointerEvent("pointerenter", {
              bubbles: false,
              clientX: r.left + 12,
              clientY: r.top + 12
            })
          );
          card.dispatchEvent(
            new MouseEvent("mouseenter", {
              bubbles: false,
              clientX: r.left + 12,
              clientY: r.top + 12
            })
          );
        }
        await delay(80);
      });
      const byId = /* @__PURE__ */ new Map();
      const cards = Array.from(document.querySelectorAll("flow-project-card"));
      for (const card of cards) {
        if (!(card instanceof HTMLElement)) continue;
        const link = card.querySelector('a[href*="/project/"]');
        const href = link?.getAttribute("href") || "";
        let pid = null;
        const m = /\/project\/([^/?#]+)/.exec(href);
        if (m) pid = m[1];
        if (!pid) {
          for (const attr of card.getAttributeNames()) {
            const val = card.getAttribute(attr) || "";
            const um = UUID_RE.exec(val);
            if (um) {
              pid = um[0];
              break;
            }
          }
        }
        if (!pid) {
          const ng = card.__ngContext__;
          if (Array.isArray(ng)) {
            pid = extractIdFromObject(ng, 0, /* @__PURE__ */ new Set());
          } else if (typeof ng === "number") {
            for (const sm of seenMaps) {
              try {
                const lv = sm.get(ng);
                if (Array.isArray(lv)) {
                  pid = extractIdFromObject(lv, 0, /* @__PURE__ */ new Set());
                  if (pid) break;
                }
              } catch {
              }
            }
          }
        }
        const titleNode = card.querySelector(
          'input[aria-label="Editable text"], [class*="title"], h2, h3, h4'
        ) || card;
        const rawText = ((titleNode instanceof HTMLInputElement ? titleNode.value : "") || elText(titleNode) || "").split(/\r?\n/).map((s) => s.trim()).find((s) => s.length > 0 && !/^(?:more_vert|delete)$/i.test(s));
        const key = pid || `card:${rawText || byId.size}`;
        if (!byId.has(key)) {
          byId.set(key, {
            id: pid,
            title: rawText || null,
            url: pid ? buildProjectUrl(pid) : null,
            _card: card
          });
        }
      }
      for (const a of document.querySelectorAll('a[href*="/project/"]')) {
        if (!(a instanceof HTMLElement)) continue;
        const href = a.getAttribute("href") || "";
        const m = /\/project\/([^/?#]+)/.exec(href);
        if (!m) continue;
        const pid = m[1];
        if (!byId.has(pid)) {
          const title = elText(a).split(/\r?\n/).map((s) => s.trim()).find(Boolean);
          const cardParent = a.closest("flow-project-card");
          byId.set(pid, {
            id: pid,
            title: title || null,
            url: new URL(href, location.origin).href,
            _card: cardParent instanceof HTMLElement ? cardParent : a
          });
        }
      }
      return Array.from(byId.values());
    }
    async function runAndAwaitNetwork(triggerFn, waitStartMs = 350, maxWaitMs = 8e3) {
      const origFetch = window.fetch;
      const origXhrOpen = XMLHttpRequest.prototype.open;
      const origXhrSend = XMLHttpRequest.prototype.send;
      const xhrUrls = /* @__PURE__ */ new WeakMap();
      const inFlight = [];
      const isTelemetry = (rawUrl) => {
        const s = String(rawUrl || "");
        return s.includes("play.google.com/log") || s.includes("/jserror") || s.includes("google-analytics");
      };
      try {
        window.fetch = function(input, init) {
          const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url || "";
          const p = origFetch.call(this, input, init);
          if (!isTelemetry(url)) {
            inFlight.push(p.catch(() => null));
          }
          return p;
        };
        XMLHttpRequest.prototype.open = function(method2, url, asyncFlag = true, username, password) {
          xhrUrls.set(this, String(url || ""));
          if (arguments.length <= 2) {
            origXhrOpen.call(this, method2, url, true);
          } else {
            origXhrOpen.call(
              this,
              method2,
              url,
              Boolean(asyncFlag),
              username ?? null,
              password ?? null
            );
          }
        };
        XMLHttpRequest.prototype.send = function(body) {
          if (!isTelemetry(xhrUrls.get(this))) {
            inFlight.push(
              new Promise((res) => {
                this.addEventListener("loadend", () => res(), { once: true });
              })
            );
          }
          origXhrSend.call(this, body);
        };
        await triggerFn();
        await delay(waitStartMs);
        if (inFlight.length > 0) {
          await Promise.race([Promise.allSettled(inFlight), delay(maxWaitMs)]);
        }
      } finally {
        window.fetch = origFetch;
        XMLHttpRequest.prototype.open = origXhrOpen;
        XMLHttpRequest.prototype.send = origXhrSend;
      }
    }
    const action = String(req?.action || "list").toLowerCase();
    if (action === "list") {
      const items = await scanCards();
      return {
        ok: true,
        projects: items.map(({ id, title, url }) => ({ id, title, url }))
      };
    }
    if (action === "set_title") {
      const desired = String(req?.title || "").trim();
      if (!desired) return { ok: false, error: "empty_title" };
      let input = null;
      for (let i = 0; i < 40; i++) {
        const cand = document.querySelector(
          'flow-editable-text input.editable-text-input, input[aria-label="Editable text"], .editable-text-input'
        );
        if (cand instanceof HTMLInputElement && cand.getClientRects().length > 0) {
          input = cand;
          break;
        }
        await delay(100);
      }
      if (!input) return { ok: false, error: "project_title_input_not_found" };
      const titleInput = input;
      const host = titleInput.closest("flow-editable-text");
      if ((titleInput.value || "").trim() === desired) {
        return { ok: true, title: desired };
      }
      await runAndAwaitNetwork(
        async () => {
          titleInput.focus();
          titleInput.dispatchEvent(new FocusEvent("focus", { bubbles: false }));
          await delay(50);
          setNativeValue(titleInput, desired);
          await delay(50);
          const doneBtn = (host || document).querySelector(
            'button[aria-label="Done"]'
          );
          if (doneBtn instanceof HTMLElement) {
            doneBtn.click();
          } else {
            titleInput.dispatchEvent(
              new KeyboardEvent("keydown", {
                key: "Enter",
                code: "Enter",
                keyCode: 13,
                which: 13,
                bubbles: true,
                cancelable: true
              })
            );
          }
          await delay(60);
          if (host && (host.querySelector(".editable-text-container.editing") || (titleInput.value || "").trim() !== desired)) {
            try {
              const lv = resolveLView(host);
              if (Array.isArray(lv)) {
                const titleFormat = projectTitleFormat();
                for (const slot of lv) {
                  const emitter = readOwn(slot, titleFormat.saveEmitter);
                  const state = readOwn(slot, titleFormat.stateSignal);
                  if (typeof emitter?.emit === "function" && typeof state?.set === "function") {
                    emitter.emit(desired);
                    state.set({ state: "viewing" });
                    break;
                  }
                }
              }
            } catch {
            }
          }
        },
        400,
        6e3
      );
      const isSettledTitle = () => !host?.querySelector(".editable-text-container.editing") && (titleInput.value || "").trim() === desired;
      await delay(300);
      for (let i = 0; i < 30; i++) {
        if (isSettledTitle()) {
          await delay(200);
          if (isSettledTitle()) {
            return { ok: true, confirmed: true, title: desired };
          }
        }
        await delay(150);
      }
      return { ok: false, error: "project_title_not_confirmed" };
    }
    if (action === "delete") {
      const targetId = req?.project_id ? String(req.project_id).trim() : "";
      const targetTitle = req?.title ? String(req.title).trim() : "";
      const matchesTarget = (p) => {
        if (targetId && p.id === targetId) return true;
        if (targetTitle && p.title && p.title.toLowerCase() === targetTitle.toLowerCase()) {
          return true;
        }
        return false;
      };
      const items = await scanCards();
      const hit = items.find(matchesTarget);
      if (!hit || !hit._card) {
        return { ok: false, error: "project_card_not_found" };
      }
      const beforeMatches = items.filter(matchesTarget).length;
      const deletedId = hit.id;
      const card = hit._card;
      card.scrollIntoView({ block: "center" });
      await delay(100);
      const r = card.getBoundingClientRect();
      card.dispatchEvent(
        new PointerEvent("pointerenter", {
          bubbles: false,
          clientX: r.left + r.width / 2,
          clientY: r.top + r.height / 2
        })
      );
      card.dispatchEvent(
        new MouseEvent("mouseenter", {
          bubbles: false,
          clientX: r.left + r.width / 2,
          clientY: r.top + r.height / 2
        })
      );
      await delay(150);
      let delBtn = card.querySelector('button[aria-label="Delete project"]');
      if (!delBtn) {
        const moreBtn = card.querySelector(
          'button[aria-label*="More" i], button[aria-haspopup="menu"]'
        );
        if (moreBtn instanceof HTMLElement) {
          moreBtn.click();
          await delay(200);
          delBtn = document.querySelector(
            'button[aria-label="Delete project"], [role="menuitem"][aria-label*="Delete" i]'
          ) || Array.from(
            document.querySelectorAll('button, [role="menuitem"]')
          ).find((el) => /\bdelete project\b/i.test(elText(el))) || null;
        }
      }
      if (!(delBtn instanceof HTMLElement)) {
        return { ok: false, error: "delete_project_button_not_found" };
      }
      delBtn.click();
      let confirmBtn = null;
      for (let i = 0; i < 25; i++) {
        await delay(100);
        const dialogs = Array.from(
          document.querySelectorAll(
            '[role="dialog"], .mat-mdc-dialog-container, .cdk-overlay-pane'
          )
        );
        for (const dlg of dialogs) {
          if (!/delete this project/i.test(dlg.textContent || "")) continue;
          const foundBtn = Array.from(dlg.querySelectorAll("button")).find(
            (b) => /\bdelete project\b/i.test(
              elText(b) || (b.getAttribute("aria-label") || "").trim()
            )
          );
          if (foundBtn instanceof HTMLElement) {
            confirmBtn = foundBtn;
            break;
          }
        }
        if (confirmBtn) break;
      }
      if (!confirmBtn) {
        return { ok: false, error: "delete_confirm_button_not_found" };
      }
      const finalConfirm = confirmBtn;
      await runAndAwaitNetwork(
        async () => {
          finalConfirm.click();
        },
        350,
        8e3
      );
      for (let i = 0; i < 60; i++) {
        if (!document.body.contains(card)) break;
        await delay(100);
      }
      const entryRemoved = (entries) => deletedId ? !entries.some((p) => p.id === deletedId) : entries.filter(matchesTarget).length < beforeMatches;
      await delay(300);
      for (let i = 0; i < 20; i++) {
        if (entryRemoved(await scanCards())) {
          await delay(250);
          if (entryRemoved(await scanCards())) {
            return {
              ok: true,
              confirmed: true,
              deleted_id: hit.id,
              deleted_title: hit.title
            };
          }
        }
        await delay(250);
      }
      return { ok: false, error: "delete_card_still_present" };
    }
    return { ok: false, error: `unknown_project_action:${action}` };
  }

  // ts/scene_ops.ts
  var SCENE_CONFIRM_ATTEMPTS = 8;
  var SCENE_CONFIRM_INTERVAL_MS = 1e3;
  var SCENE_ADD_CLIPS_TIMEOUT_MS = 45e3;
  var PRE_SUBMIT_ERRORS = /* @__PURE__ */ new Set([
    "unsupported_front_end",
    "project_store_changed",
    "store_mutate_missing"
  ]);
  function readClipIdentity(clip) {
    const wf = clip?.workflowId;
    const media = clip?.primaryMediaId;
    return {
      workflowId: wf == null || wf === "" ? null : String(wf),
      primaryMediaId: media == null || media === "" ? null : String(media)
    };
  }
  function sourcePrimaryMediaId(rawTile) {
    const tile = legacyTile(rawTile);
    const raw = tile?.primaryMediaId ?? (rawTile ? findMediaContainer(rawTile)?.[1].id : void 0) ?? null;
    return raw == null || raw === "" ? null : String(raw);
  }
  function isInvalidSceneTile(tile) {
    return Boolean(
      tile && (isTrashedTile(tile) || tile.isPending === true || typeof tile.type === "string" && tile.type.toUpperCase() !== "SCENE")
    );
  }
  function findLiveSceneTile(tiles, sceneId) {
    if (!(tiles instanceof Map)) return null;
    const candidate = tiles.get(sceneId);
    if (candidate && !isTrashedTile(candidate) && !candidate.isPending && String(candidate.type ?? "SCENE").toUpperCase() === "SCENE") {
      return candidate;
    }
    for (const [id, tile] of tiles.entries()) {
      if (String(tile?.id ?? id) === sceneId && !isTrashedTile(tile) && !tile?.isPending && String(tile?.type ?? "").toUpperCase() === "SCENE") {
        return tile;
      }
    }
    return null;
  }
  function clipMatchesPrior(actual, prior) {
    if (prior.workflowId !== null && actual.workflowId !== null) {
      return actual.workflowId === prior.workflowId;
    }
    if (prior.workflowId !== null && actual.workflowId === prior.workflowId) {
      return true;
    }
    return prior.primaryMediaId !== null && actual.primaryMediaId === prior.primaryMediaId;
  }
  function clipMatchesExpected(actual, expected) {
    if (actual.workflowId !== null && (actual.workflowId === expected.workflowId || actual.workflowId === expected.assetId)) {
      return true;
    }
    return expected.primaryMediaId !== null && actual.primaryMediaId === expected.primaryMediaId;
  }
  function sceneClipsConfirmed(before, afterScene, expected, position) {
    const after = sceneContents(afterScene).clips.map(readClipIdentity);
    if (after.length !== before.length + expected.length) return false;
    const insertAt = typeof position === "number" && Number.isFinite(position) ? Math.max(0, Math.min(Math.trunc(position), before.length)) : before.length;
    return before.slice(0, insertAt).every((b, i) => clipMatchesPrior(after[i], b)) && expected.every((exp, i) => clipMatchesExpected(after[insertAt + i], exp)) && before.slice(insertAt).every((b, i) => clipMatchesPrior(after[insertAt + expected.length + i], b));
  }
  async function sceneOp(req) {
    const build = readBuildLabel();
    if (!activeProjectStoreFormat()) {
      clearProjectStore();
      return { ok: false, error: "unsupported_front_end", build };
    }
    const helper = runtimeState.store;
    if (!helper || !helper.isCurrent()) {
      if (helper) clearStore();
      return { ok: false, error: "store_not_bound" };
    }
    if (!helper.isReady()) {
      return { ok: false, error: "store_loading" };
    }
    const getMap = () => helper.getTileMap();
    let tileMap2 = getMap();
    if (!(tileMap2 instanceof Map) || !helper.mutate) {
      return { ok: false, error: "store_not_bound" };
    }
    const action = String(req?.action || "").toLowerCase();
    const resolveWfIds = (ids) => ids.map((id) => String((tileMap2 ?? getMap())?.get(id)?.workflowId || id));
    if (action === "create") {
      if (projectMutationPending) {
        return { ok: false, error: "project_mutation_pending" };
      }
      const projectId = helper.projectId;
      const store = projectId ? currentProjectStore(projectId) : null;
      if (projectId && projectsToRefresh.has(projectId)) {
        const refreshed = store ? await refreshAfterUnknown(store) : null;
        if (!refreshed) {
          return { ok: false, error: "project_refresh_failed", project_id: projectId };
        }
        tileMap2 = refreshed;
      }
      const assetIds = Array.isArray(req?.asset_ids) ? req.asset_ids.map(String) : [];
      const created = await createScene(helper, getMap, resolveWfIds(assetIds));
      if (!created?.ok || !created.id) {
        return created || { ok: false, error: "created_scene_id_not_found" };
      }
      if (req?.name && helper.rename) {
        try {
          await helper.rename(created.id, String(req.name));
          await delay(400);
        } catch (err) {
          return {
            ok: false,
            error: err instanceof Error ? err.message : String(err ?? "scene_rename_failed")
          };
        }
      }
      return {
        ok: true,
        id: created.id,
        name: req?.name ? String(req.name) : null
      };
    }
    if (action === "prepare_add_clips") {
      const sceneId = String(req?.scene_id || "").trim();
      const assetIds = Array.isArray(req?.asset_ids) ? req.asset_ids.map((id) => String(id).trim()).filter(Boolean) : [];
      if (!sceneId || !assetIds.length) {
        return { ok: false, error: "scene_id_and_asset_ids_required" };
      }
      if (projectMutationPending) {
        return { ok: false, error: "project_mutation_pending" };
      }
      const projectId = helper.projectId;
      const store = projectId ? currentProjectStore(projectId) : null;
      if (projectId && projectsToRefresh.has(projectId)) {
        const refreshed = store ? await refreshAfterUnknown(store) : null;
        if (!refreshed) {
          return { ok: false, error: "project_refresh_failed", project_id: projectId };
        }
        tileMap2 = refreshed;
      }
      if (isInvalidSceneTile(tileMap2.get(sceneId))) {
        return { ok: false, error: "scene_not_found", scene_id: sceneId };
      }
      return { ok: true, project_id: projectId };
    }
    if (action === "add_clips") {
      const sceneId = String(req?.scene_id || "").trim();
      const assetIds = Array.isArray(req?.asset_ids) ? req.asset_ids.map((id) => String(id).trim()).filter(Boolean) : [];
      if (!sceneId || !assetIds.length) {
        return { ok: false, error: "scene_id_and_asset_ids_required" };
      }
      if (projectMutationPending) {
        return { ok: false, error: "project_mutation_pending" };
      }
      const projectId = helper.projectId;
      const store = projectId ? currentProjectStore(projectId) : null;
      const mutation = beginProjectMutation();
      let baseline;
      let expectedClips;
      try {
        if (projectId && projectsToRefresh.has(projectId)) {
          const refreshed = store ? await refreshAfterUnknown(store) : null;
          if (!refreshed) {
            mutation.finish();
            return { ok: false, error: "project_refresh_failed", project_id: projectId };
          }
          tileMap2 = refreshed;
        }
        if (isInvalidSceneTile(tileMap2.get(sceneId))) {
          mutation.finish();
          return { ok: false, error: "scene_not_found", scene_id: sceneId };
        }
        const beforeScene = findLiveSceneTile(tileMap2, sceneId);
        baseline = beforeScene ? sceneContents(beforeScene).clips.map(readClipIdentity) : null;
        expectedClips = assetIds.map((assetId) => {
          const rawSource = tileMap2?.get(assetId);
          return {
            assetId,
            workflowId: String(rawSource?.workflowId || assetId),
            primaryMediaId: sourcePrimaryMediaId(rawSource)
          };
        });
      } catch (err) {
        mutation.finish();
        return {
          ok: false,
          error: err instanceof Error ? err.message : String(err ?? "project_refresh_failed")
        };
      }
      const workflowIds = expectedClips.map((clip) => clip.workflowId);
      let callbackErr = null;
      let resolveSettled = () => {
      };
      let rejectSettled = () => {
      };
      const settledPromise = new Promise((resolve, reject) => {
        resolveSettled = resolve;
        rejectSettled = reject;
      });
      const completion = {
        resolve: () => {
          if (callbackErr === null) {
            resolveSettled();
          }
        },
        reject: (err) => {
          callbackErr ??= err;
          rejectSettled(callbackErr);
        }
      };
      if (projectId) projectsToRefresh.add(projectId);
      let mutateSettled = false;
      let releaseOnMutateSettle = false;
      let lateError = null;
      const payload = mutation.attach({
        type: "add_workflows_to_scene",
        Lc: sceneId,
        Ic: sceneId,
        rg: workflowIds,
        YWa: workflowIds,
        position: typeof req.position === "number" ? req.position : void 0,
        Mh: void 0,
        Eh: void 0,
        De: completion,
        ve: completion
      });
      const mutatePromise = Promise.resolve().then(() => helper.mutate(payload));
      void mutatePromise.then(
        () => {
          mutateSettled = true;
          completion.resolve();
          if (releaseOnMutateSettle) {
            mutation.finish();
          }
        },
        (err) => {
          mutateSettled = true;
          const message = err instanceof Error ? err.message : String(err ?? "add_workflows_failed");
          if (message === "mutation_timeout") {
            rejectSettled(new Error("mutation_timeout"));
          } else {
            lateError ??= message;
            completion.reject(err);
          }
          if (releaseOnMutateSettle) {
            mutation.finish();
          }
        }
      );
      void settledPromise.then(
        () => void 0,
        (err) => {
          const message = err instanceof Error ? err.message : String(err ?? "add_workflows_failed");
          if (message !== "mutation_timeout") {
            lateError ??= message;
          }
        }
      );
      try {
        let timer;
        const outcome = await Promise.race([
          settledPromise.then(
            () => ({ kind: "settled" }),
            (err) => {
              const message = err instanceof Error ? err.message : String(err ?? "add_workflows_failed");
              if (message === "mutation_timeout") {
                return { kind: "timeout" };
              }
              return {
                kind: "rejected",
                error: message,
                preSubmit: PRE_SUBMIT_ERRORS.has(message)
              };
            }
          ),
          new Promise((resolve) => {
            timer = setTimeout(() => {
              resolve({ kind: "timeout" });
            }, SCENE_ADD_CLIPS_TIMEOUT_MS);
          })
        ]).finally(() => {
          if (timer !== void 0) clearTimeout(timer);
        });
        if (outcome.kind === "rejected") {
          if (mutateSettled) {
            mutation.finish();
          } else {
            releaseOnMutateSettle = true;
          }
          if (outcome.preSubmit && projectId) {
            projectsToRefresh.delete(projectId);
          }
          return { ok: false, error: outcome.error };
        }
        if (outcome.kind === "timeout") {
          let confirmed = false;
          for (let attempt = 0; attempt < SCENE_CONFIRM_ATTEMPTS && !confirmed; attempt += 1) {
            if (attempt > 0) await delay(SCENE_CONFIRM_INTERVAL_MS);
            const freshTiles = store ? await fetchProjectStore(store) : null;
            const afterScene = findLiveSceneTile(freshTiles, sceneId);
            confirmed = baseline !== null && afterScene !== null && sceneClipsConfirmed(baseline, afterScene, expectedClips, req.position);
            if (lateError !== null) break;
          }
          if (confirmed) {
            mutation.finish();
            if (projectId) projectsToRefresh.delete(projectId);
            return {
              ok: true,
              scene_id: sceneId,
              added: assetIds.length,
              confirmed: true
            };
          }
          if (lateError !== null) {
            if (mutateSettled) {
              mutation.finish();
            } else {
              releaseOnMutateSettle = true;
            }
            return { ok: false, error: lateError };
          }
          if (mutateSettled) {
            mutation.finish();
          } else {
            releaseOnMutateSettle = true;
          }
          return {
            ok: false,
            error: "outcome_unknown",
            project_id: projectId,
            stage: "add_clips",
            scene_id: sceneId,
            asset_ids: assetIds
          };
        }
        mutation.finish();
        if (projectId) projectsToRefresh.delete(projectId);
        await delay(400);
        return { ok: true, scene_id: sceneId, added: assetIds.length };
      } catch (err) {
        if (mutateSettled) {
          mutation.finish();
        } else {
          releaseOnMutateSettle = true;
        }
        return {
          ok: false,
          error: "outcome_unknown",
          detail: err instanceof Error ? err.message : String(err),
          project_id: projectId,
          stage: "add_clips",
          scene_id: sceneId,
          asset_ids: assetIds
        };
      }
    }
    return { ok: false, error: `unknown_scene_action:${action}` };
  }

  // ts/setup_generation.ts
  function escapeRegex(s) {
    return String(s).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  }
  function findComposerRoot(tb) {
    if (!tb) return document;
    let cur = tb.parentElement;
    for (let i = 0; i < 6 && cur; i++) {
      if (cur.querySelector('button[disabled], button:not([disabled]), [role="tab"]') && cur.getBoundingClientRect().height >= 80) {
        return cur;
      }
      cur = cur.parentElement;
    }
    return document;
  }
  function clickByText(regex, scopeRoot, allowDocFallback = true) {
    const searchRoots = scopeRoot && scopeRoot !== document ? allowDocFallback ? [scopeRoot, document] : [scopeRoot] : [document];
    const interactiveSel = 'button, [role="tab"], [role="option"], [role="menuitem"], [role="radio"]';
    const isExcludedButton = (el) => {
      const aria = (el.getAttribute("aria-label") || "").trim();
      return aria === "Select model family" || aria === "Settings trigger";
    };
    for (const root of searchRoots) {
      const els = Array.from(
        root.querySelectorAll(
          'button, [role="tab"], [role="option"], [role="menuitem"], [role="radio"], .model-select-option'
        )
      );
      const hit = els.find((el) => {
        if (!isVisibleEnabled(el) || isExcludedButton(el)) return false;
        if (!el.matches(interactiveSel)) {
          const inner = el.querySelector(interactiveSel);
          if (inner && (!isVisibleEnabled(inner) || isExcludedButton(inner))) {
            return false;
          }
        }
        const aria = (el.getAttribute("aria-label") || "").trim();
        const raw = elText(el);
        const tail = raw.split(/\r?\n/).map((s) => s.trim()).filter(Boolean).pop() || "";
        return regex.test(aria) || regex.test(raw) || regex.test(tail);
      });
      if (hit) {
        const targetBtn = hit.matches(interactiveSel) ? hit : Array.from(hit.querySelectorAll(interactiveSel)).find(
          (b) => isVisibleEnabled(b) && !isExcludedButton(b)
        ) || hit;
        targetBtn.click();
        return true;
      }
    }
    return false;
  }
  function clickInsideGroup(groupLabel, regex, scopeRoot) {
    const settingsRoot = document.querySelector(
      "flow-prompt-box-settings, .settings-content-overlay"
    ) || document;
    const group = settingsRoot.querySelector(`[aria-label="${groupLabel}"]`) || settingsRoot.querySelector(`[aria-label*="${groupLabel}" i]`) || document.querySelector(`[aria-label="${groupLabel}"]`) || document.querySelector(`[aria-label*="${groupLabel}" i]`);
    if (group && clickByText(regex, group, false)) {
      return true;
    }
    return clickByText(regex, scopeRoot, false);
  }
  function findDurationRangeInput(roots) {
    const selectors = [
      'flow-duration-slider input[type="range"][aria-label="Length" i]',
      'flow-duration-slider input[type="range"][aria-label="Extend Length" i]',
      'input[type="range"][aria-label="Length" i]',
      'input[type="range"][aria-label="Extend Length" i]',
      'flow-duration-slider input[type="range"]'
    ];
    for (const sel of selectors) {
      for (const root of roots) {
        const match = root.querySelector(sel);
        if (match instanceof HTMLInputElement) return match;
      }
    }
    return null;
  }
  function readDurationContainerText(node) {
    if (node instanceof HTMLElement) {
      return node.innerText || node.textContent || "";
    }
    return node.textContent || document.body?.innerText || document.body?.textContent || "";
  }
  async function setLengthSlider(secs, scopeRoot) {
    const overlay = document.querySelector(
      "flow-prompt-box-settings, .settings-content-overlay"
    );
    const roots = overlay && overlay !== scopeRoot ? [overlay, scopeRoot] : [overlay || scopeRoot];
    const input = findDurationRangeInput(roots);
    if (!input) return false;
    const min = Number(input.min);
    const max = Number(input.max);
    const rawStep = Number(input.step);
    const step = Number.isFinite(rawStep) && rawStep > 0 ? rawStep : 1;
    if (!Number.isFinite(min) || !Number.isFinite(max) || max < min || (max - min) / step > 120) {
      return false;
    }
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    if (!setter) return false;
    const slider = input.closest("flow-duration-slider");
    const container = overlay || scopeRoot;
    const readShownSecs = () => {
      if (slider) {
        const m2 = /\b(\d+)\s*Sec\b/i.exec(readDurationContainerText(slider));
        if (m2) return Number(m2[1]);
      }
      const m = /(?:Extend\s+)?Length\s*(\d+)\s*Sec\b/i.exec(
        readDurationContainerText(container)
      );
      return m ? Number(m[1]) : null;
    };
    const applyValue = (val) => {
      setter.call(input, val);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new Event("change", { bubbles: true }));
    };
    const prior = input.value;
    const initialSecs = readShownSecs();
    if (initialSecs === null) return false;
    if (initialSecs === secs) {
      applyValue(prior);
      return true;
    }
    const intSteps = Number.isInteger(min) && Number.isInteger(step);
    for (let idx = min; idx <= max + 1e-9; idx += step) {
      const candidate = String(intSteps ? Math.round(idx) : idx);
      applyValue(candidate);
      await delay(40);
      if (readShownSecs() === secs) {
        return true;
      }
    }
    applyValue(prior);
    return false;
  }
  async function ensureLViewCapture(allowSettingsClick = false) {
    const hasLViewMap = () => runtimeState.ngLViewMap instanceof Map;
    if (hasLViewMap()) {
      return;
    }
    await withLViewMapCapture(async () => {
      const sel = "[mattooltip], [cdkoverlayorigin], button[aria-label], flow-agent-mode-toggle-chip button, flow-prompt-box, flow-project-page";
      const all = Array.from(document.querySelectorAll(sel));
      const visible = all.filter((el) => el.getClientRects().length > 0);
      const tipEls = (visible.length > 0 ? visible : all).slice(0, 12);
      await hoverProbe(tipEls, 60);
    });
    if (hasLViewMap()) {
      return;
    }
    if (allowSettingsClick) {
      const sBtn = document.querySelector(
        'flow-prompt-box button[aria-label="Settings trigger"], button[aria-label="Settings trigger"]'
      );
      if (isVisibleEnabled(sBtn) && !settingsOpen()) {
        await withLViewMapCapture(async () => {
          sBtn.click();
          await delay(140);
        });
      }
    }
  }
  async function setupGeneration(cfg) {
    const onEditPage = /\/edit\//.test(location.pathname || "");
    if (!onEditPage) {
      const textbox = await ensureManualComposer();
      if (!textbox) return { ok: false, error: "manual_prompt_not_ready" };
      await ensureLViewCapture(true);
      const settingsBtn = document.querySelector(
        'flow-prompt-box button[aria-label="Settings trigger"], button[aria-label="Settings trigger"]'
      );
      const scope = findComposerRoot(textbox);
      if (isVisibleEnabled(settingsBtn) && !settingsOpen()) {
        await withLViewMapCapture(async () => {
          settingsBtn.click();
          await delay(180);
        });
      }
      const settingsScope = () => document.querySelector(
        "flow-prompt-box-settings, .settings-content-overlay"
      ) || scope;
      const mode = String(cfg.mode || "video").toLowerCase();
      if (mode === "image" || mode === "character" || mode === "scene") {
        clickInsideGroup(
          "Mode",
          /\b(image|images|create image)\b/i,
          settingsScope()
        );
      } else {
        clickInsideGroup(
          "Mode",
          /\b(video|videos|create video)\b/i,
          settingsScope()
        );
      }
      await delay(140);
      try {
        if (cfg.video_type && mode === "video") {
          const vt = String(cfg.video_type).trim();
          const vtRe = /ingredient/i.test(vt) ? /\bingredients?\b/i : /\bframes?\b/i;
          if (clickInsideGroup("Video type", vtRe, settingsScope())) {
            await delay(120);
          }
        }
      } catch {
      }
      try {
        if (cfg.aspect) {
          const a = String(cfg.aspect).trim();
          const aspectRe = a === "16:9" ? /\b16:9\b|\blandscape\b/i : a === "9:16" ? /\b9:16\b|\bportrait\b/i : a === "1:1" ? /\b1:1\b|\bsquare\b/i : new RegExp(escapeRegex(a), "i");
          if (clickInsideGroup("Aspect ratio", aspectRe, settingsScope())) {
            await delay(120);
          }
        }
      } catch {
      }
      try {
        if (cfg.count != null) {
          const n = escapeRegex(String(cfg.count));
          const countRe = new RegExp(
            `^(?:${n}|x${n}|${n}x|${n}\\s*(?:outputs?|results?|images?|videos?))$`,
            "i"
          );
          if (clickInsideGroup("Output count", countRe, settingsScope())) {
            await delay(120);
          }
        }
      } catch {
      }
      try {
        if (cfg.duration && mode === "video") {
          const rawDur = String(cfg.duration).replace(/s$/i, "").trim();
          const secs = Number.parseInt(rawDur, 10);
          const curScope = settingsScope();
          if (Number.isFinite(secs) && await setLengthSlider(secs, curScope)) {
            await delay(160);
          } else {
            const d = escapeRegex(rawDur);
            const hasDurGroup = Boolean(
              document.querySelector('[aria-label*="Video duration" i]')
            );
            const durRe = hasDurGroup ? new RegExp(`\\b${d}\\s*s\\b|\\b${d}\\b`, "i") : new RegExp(`\\b${d}\\s*(?:s|sec)\\b`, "i");
            if (clickInsideGroup("Video duration", durRe, curScope)) {
              await delay(120);
            }
          }
        }
      } catch {
      }
      try {
        if (cfg.resolution && mode === "video") {
          const rRe = new RegExp(escapeRegex(String(cfg.resolution).trim()), "i");
          if (clickInsideGroup("Video resolution", rRe, settingsScope())) {
            await delay(120);
          }
        }
      } catch {
      }
      try {
        if (cfg.model) {
          const flexPattern = escapeRegex(String(cfg.model).trim()).replace(
            /[-_\s]+/g,
            "[\\s\\-_]*"
          );
          const modelRe = new RegExp(flexPattern, "i");
          const familyBtn = document.querySelector(
            'button[aria-label="Select model family"]'
          );
          if (isVisibleEnabled(familyBtn)) {
            familyBtn.click();
            let pickerPane = null;
            for (let w = 0; w < 8; w += 1) {
              await delay(50);
              pickerPane = document.querySelector(".flow-model-picker-panel") || Array.from(document.querySelectorAll(".cdk-overlay-pane")).reverse().find(
                (p) => !p.querySelector(".mdc-tooltip") && !p.contains(familyBtn)
              ) || null;
              if (pickerPane) break;
            }
            if (pickerPane) {
              clickByText(modelRe, pickerPane, false);
            }
            await delay(120);
            await closeModelMenu();
          } else if (clickByText(modelRe, settingsScope(), false)) {
            await delay(120);
          }
        }
      } catch {
      }
      try {
        if (mode === "video" && cfg.model) {
          if (cfg.resolution) {
            const rRe = new RegExp(escapeRegex(String(cfg.resolution).trim()), "i");
            if (clickInsideGroup("Video resolution", rRe, settingsScope())) {
              await delay(120);
            }
          }
          if (cfg.duration) {
            const secs = Number.parseInt(String(cfg.duration).replace(/s$/i, ""), 10);
            if (Number.isFinite(secs) && await setLengthSlider(secs, settingsScope())) {
              await delay(160);
            }
          }
        }
      } catch {
      }
      try {
        const liveUx = findLiveBasePromptBox(
          false,
          findPromptBoxHost(findProjectPageInstance())
        );
        const curMode = String(liveUx?.Qa?.config?.mode?.() || "");
        const wantImageMode = mode === "image" || mode === "character" || mode === "scene";
        if (wantImageMode && curMode && curMode !== "IMAGE") {
          clickInsideGroup("Mode", /\bimage\b/i, settingsScope());
          await delay(140);
        } else if (!wantImageMode && curMode && !curMode.startsWith("VIDEO")) {
          clickInsideGroup("Mode", /\bvideo\b/i, settingsScope());
          await delay(140);
          if (cfg.video_type) {
            const vt = String(cfg.video_type).trim();
            const vtRe = /ingredient/i.test(vt) ? /\bingredients?\b/i : /\bframes?\b/i;
            if (clickInsideGroup("Video type", vtRe, settingsScope())) {
              await delay(120);
            }
          }
        }
        if (cfg.count != null && typeof liveUx?.Qa?.config?.outputCount === "function" && Number(liveUx.Qa.config.outputCount()) !== Number(cfg.count)) {
          const settingsEl = document.querySelector("flow-prompt-box-settings");
          if (settingsEl) {
            let lv = resolveLView(settingsEl);
            for (let d = 0; d < 4 && Array.isArray(lv); d += 1) {
              const iw = lv.find(
                (c) => Boolean(
                  c && typeof c === "object" && !(c instanceof Node) && (typeof c.Osa === "function" || typeof c.Ula === "function")
                )
              );
              if (iw) {
                if (typeof iw.Osa === "function") {
                  iw.Osa(Number(cfg.count));
                } else if (typeof iw.Ula === "function") {
                  iw.Ula(Number(cfg.count));
                }
                await delay(100);
                break;
              }
              lv = Array.isArray(lv[3]) ? lv[3] : Array.isArray(lv[15]) ? lv[15] : null;
            }
          }
        }
      } catch {
      }
      if (settingsOpen()) {
        await closeSettingsAndMenus();
      }
    }
    return { ok: true };
  }

  // ts/submit_generation.ts
  function readCandidateValidatorReason(cand) {
    if (!cand || typeof cand !== "object" || cand instanceof Node) return "";
    try {
      const vVFn = readOwn(cand, "vV");
      if (typeof vVFn === "function") {
        const msg = String(vVFn.call(cand) || "").trim();
        if (msg) return msg;
      }
      const sLFn = readOwn(cand, "sL");
      if (typeof sLFn === "function") {
        const msg = String(sLFn.call(cand) || "").trim();
        if (msg) return msg;
      }
      const qa = readOwn(cand, "Qa");
      const qaFf = readOwn(qa, "Ff");
      const qaLf = readOwn(qa, "lf");
      const qaMsg = String(qaFf?.N7a?.() || qaLf?.jYa?.() || "").trim();
      if (qaMsg) return qaMsg;
      const applyFn = readOwn(cand, "Gp") ?? readOwn(cand, "Wn");
      if (typeof applyFn === "function") {
        const directFf = readOwn(cand, "Ff");
        const directLf = readOwn(cand, "lf");
        const directMsg = String(
          directFf?.N7a?.() || directLf?.jYa?.() || ""
        ).trim();
        if (directMsg) return directMsg;
      }
    } catch {
    }
    return "";
  }
  async function submitGeneration() {
    const isVisible = (b) => Boolean(b instanceof HTMLElement && b.getClientRects().length > 0);
    async function prepareTarget(btn, method2) {
      btn.scrollIntoView({ block: "center", inline: "nearest" });
      await delay(40);
      let r = btn.getBoundingClientRect();
      if (!(r.width > 0 && r.height > 0)) {
        return {
          ok: false,
          error: "submit_button_zero_rect",
          detail: method2
        };
      }
      let cx = r.left + r.width / 2;
      let cy = r.top + r.height / 2;
      let hit = document.elementFromPoint(cx, cy);
      if (hit && hit !== btn && !btn.contains(hit)) {
        document.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "Escape",
            code: "Escape",
            keyCode: 27,
            which: 27,
            bubbles: true,
            cancelable: true
          })
        );
        await delay(120);
        btn.scrollIntoView({ block: "center", inline: "nearest" });
        await delay(40);
        r = btn.getBoundingClientRect();
        if (!(r.width > 0 && r.height > 0)) {
          return {
            ok: false,
            error: "submit_button_zero_rect",
            detail: method2
          };
        }
        cx = r.left + r.width / 2;
        cy = r.top + r.height / 2;
        hit = document.elementFromPoint(cx, cy);
      }
      return {
        ok: true,
        method: method2,
        x: cx,
        y: cy,
        hit_tag: hit ? hit.tagName?.toLowerCase() || null : null,
        hit_inside_btn: Boolean(hit && (hit === btn || btn.contains(hit)))
      };
    }
    const onEditPage = /\/edit\//.test(location.pathname || "");
    const agentSelector = "flow-agent-panel, .agent-panel-wrapper, flow-creative-agent-prompt-box";
    const scopedSelectors = onEditPage ? [
      'flow-edit-video-prompt-box button[aria-label="Start generation"]',
      'flow-editor-page button[aria-label="Start generation"]',
      'flow-scene-builder button[aria-label="Start generation"]',
      'button[aria-label="Start generation"]'
    ] : [
      'flow-prompt-box flow-base-prompt-box button[aria-label="Start generation"]',
      'flow-prompt-box button[aria-label="Start generation"]'
    ];
    const warningRoots = () => {
      const roots = (onEditPage ? [
        document.querySelector("flow-edit-video-prompt-box"),
        document.querySelector("flow-editor-page"),
        document.querySelector("flow-scene-builder")
      ] : [
        document.querySelector("flow-prompt-box flow-base-prompt-box"),
        document.querySelector("flow-prompt-box")
      ]).filter((el) => Boolean(el));
      roots.push(document);
      return roots;
    };
    const checkWarning = () => {
      const w = findComposerWarning(warningRoots(), !onEditPage);
      if (!w) return null;
      return {
        ok: false,
        error: w.kind === "credit" ? "credit_quota_exceeded" : "high_demand_warning",
        detail: w.detail
      };
    };
    const findStartButton = () => {
      for (const sel of scopedSelectors) {
        const match = Array.from(document.querySelectorAll(sel)).find(
          (b) => {
            if (!isVisible(b)) return false;
            if (!onEditPage && b.closest(agentSelector)) {
              return false;
            }
            return true;
          }
        );
        if (match) return match;
      }
      const fallback = Array.from(
        document.querySelectorAll('button[aria-label="Start generation"]')
      ).find((b) => {
        if (!isVisible(b)) return false;
        if (!onEditPage && b.closest(agentSelector)) {
          return false;
        }
        return true;
      });
      return fallback ?? null;
    };
    for (let i = 0; i < 120; i += 1) {
      const exact = findStartButton();
      if (isVisibleEnabled(exact)) {
        return await prepareTarget(exact, "aria_start_generation");
      }
      const warning = checkWarning();
      if (warning) return warning;
      if (exact && isVisible(exact)) {
        await delay(100);
      } else {
        break;
      }
    }
    const warningAfter = checkWarning();
    if (warningAfter) return warningAfter;
    const exactAfter = findStartButton();
    if (exactAfter && isVisible(exactAfter) && !isVisibleEnabled(exactAfter)) {
      let reason = runtimeState.promptState?.Ff?.N7a?.() || runtimeState.promptState?.lf?.jYa?.() || "";
      if (!reason) {
        let cur = exactAfter;
        for (let depth = 0; depth < 6 && cur && !reason; depth += 1) {
          let lv = resolveLView(cur);
          for (let pDepth = 0; pDepth < 6 && Array.isArray(lv) && !reason; pDepth += 1) {
            for (const cand of lv) {
              const msg = readCandidateValidatorReason(cand);
              if (msg) {
                reason = msg;
                break;
              }
            }
            lv = Array.isArray(lv[3]) ? lv[3] : Array.isArray(lv[15]) ? lv[15] : null;
          }
          cur = cur.parentElement;
        }
      }
      if (!reason && runtimeState.ngLViewMap instanceof Map) {
        for (const lv of runtimeState.ngLViewMap.values()) {
          if (!Array.isArray(lv)) continue;
          if (lv[0] instanceof Node && !lv[0].isConnected) continue;
          if (!onEditPage && lv[0] instanceof Element && lv[0].closest(agentSelector)) {
            continue;
          }
          for (const cand of lv) {
            const msg = readCandidateValidatorReason(cand);
            if (msg) {
              reason = msg;
              break;
            }
          }
          if (reason) break;
        }
      }
      if (!reason) {
        reason = readAngularTooltip(exactAfter);
      }
      const visiblePm = Array.from(document.querySelectorAll(".ProseMirror")).find(
        (el) => el.getClientRects().length > 0 && (!onEditPage ? !el.closest(agentSelector) : true)
      );
      const detail = [
        reason,
        ((visiblePm || document.querySelector(".ProseMirror"))?.textContent || "").slice(
          0,
          40
        )
      ].filter(Boolean).join(" | ");
      return { ok: false, error: "start_generation_disabled", detail };
    }
    const btns = Array.from(document.querySelectorAll('button, [role="button"]'));
    const createBtn = btns.find((b) => {
      if (b.tagName === "A" || !isVisibleEnabled(b)) return false;
      if (!onEditPage && b.closest(agentSelector)) {
        return false;
      }
      if (b.closest(
        'flow-credit-warning-button, flow-high-demand-warning-button, .cdk-overlay-pane, [role="menu"], [role="listbox"], nav, aside'
      )) {
        return false;
      }
      const label = (b.getAttribute("aria-label") || elText(b) || b.getAttribute("title") || "").trim();
      if (/create with google flow|new project|create tool|create collection|create project|redo extend|done editing|create\s+(?:image|video|character|scene)/i.test(
        label
      )) {
        return false;
      }
      if (/\b(?:start generation|generate|extend|create)\b/i.test(label)) {
        return true;
      }
      return b.tagName === "BUTTON" && /\barrow_forward\b/i.test(label);
    });
    if (!createBtn) return { ok: false, error: "submit_button_not_found" };
    return await prepareTarget(createBtn, "fallback_button");
  }

  // ts/video_ops.ts
  function startBoundMatches(actual, expected) {
    if (expected === null || Math.abs(expected) <= 0.01) {
      return actual === null || Math.abs(actual) <= 0.01;
    }
    return typeof actual === "number" && Math.abs(actual - expected) <= 0.01;
  }
  function endBoundMatches(actual, expected, before, duration) {
    if (expected === null) {
      if (actual === null) return true;
      return typeof actual === "number" && typeof duration === "number" && duration > 0 && (before === null || Math.abs(before - duration) > 0.01) && Math.abs(actual - duration) <= 0.01;
    }
    return typeof actual === "number" && Math.abs(actual - expected) <= 0.01;
  }
  async function videoOp(req) {
    const helper = runtimeState.store;
    const getMap = () => helper?.getTileMap?.();
    const tileMap2 = getMap();
    const action = String(req?.action || "").toLowerCase();
    if (action === "trim") {
      if (!activeProjectStoreFormat()) {
        clearStore();
        return { ok: false, error: "unsupported_front_end" };
      }
      if (!helper || !helper.isCurrent()) {
        if (helper) clearStore();
        return { ok: false, error: "store_not_bound" };
      }
      if (!helper.isReady()) {
        return { ok: false, error: "store_loading" };
      }
      if (!(tileMap2 instanceof Map) || !helper.mutate) {
        return { ok: false, error: "store_not_bound" };
      }
      const id = String(req?.asset_id || "").trim();
      const rawTile = tileMap2.get(id);
      if (!rawTile) return { ok: false, error: `video_asset_not_found:${id}` };
      const tile = legacyTile(rawTile);
      const before = videoTrimBounds(tile);
      const mediaId = String(
        tile?.primaryMediaId || tile?.Fb?.id || tile?.Fb?.mediaId || tile?.fb?.mediaId || tile?.mediaId || id
      );
      const startSec = typeof req.start_seconds === "number" ? req.start_seconds : null;
      const endSec = typeof req.end_seconds === "number" ? req.end_seconds : null;
      await helper.mutate({
        type: "single_tile",
        Xc: String(tile?.id ?? id),
        Uc: String(tile?.id ?? id),
        Ve: {
          type: "set_video_trim_seconds",
          mediaId,
          Cg: startSec,
          Rf: endSec,
          Gg: startSec,
          Wf: endSec
        }
      });
      const duration = typeof tile?.durationSeconds === "number" ? tile.durationSeconds : typeof tile?.duration === "number" ? tile.duration : typeof tile?.Fb?.durationSeconds === "number" ? tile.Fb.durationSeconds : typeof tile?.Fb?.duration === "number" ? tile.Fb.duration : typeof tile?.Fb?.Lf === "number" ? tile.Fb.Lf : typeof tile?.Lf === "number" ? tile.Lf : null;
      const matchesStore = (cand) => startBoundMatches(cand.start, startSec) && endBoundMatches(cand.end, endSec, before.end, duration);
      await delay(300);
      for (let i = 0; i < 30; i++) {
        const current = getMap()?.get(id);
        if (current) {
          const bounds = videoTrimBounds(current);
          if (matchesStore(bounds)) {
            await delay(200);
            const settled = videoTrimBounds(getMap()?.get(id));
            if (matchesStore(settled)) {
              return {
                ok: true,
                confirmed: true,
                asset_id: id,
                media_id: mediaId,
                start_seconds: settled.start,
                end_seconds: settled.end
              };
            }
          }
        }
        await delay(200);
      }
      return { ok: false, error: "trim_not_confirmed" };
    }
    if (action === "prepare_extend") {
      const id = String(req?.asset_id || "").trim();
      const activeScene = /\/scene\/([^/?#]+)/.exec(location.pathname)?.[1];
      if (!activeScene || req.scene_id && activeScene !== req.scene_id) {
        if (!activeProjectStoreFormat()) {
          clearStore();
          return { ok: false, error: "unsupported_front_end" };
        }
        if (!helper || !helper.isCurrent()) {
          if (helper) clearStore();
          return { ok: false, error: "store_not_bound" };
        }
        if (!helper.isReady()) {
          return { ok: false, error: "store_loading" };
        }
        if (!(tileMap2 instanceof Map) || !helper.mutate) {
          return { ok: false, error: "store_not_bound" };
        }
        let sceneId = req?.scene_id ? String(req.scene_id).trim() : null;
        if (!sceneId) {
          const wfId = String(tileMap2.get(id)?.workflowId || id);
          const created = await createScene(helper, getMap, [wfId]);
          if (!created?.ok || !created.id) {
            return { ok: false, error: created.error ?? "failed_to_create_scene_for_extend" };
          }
          sceneId = created.id;
        }
        const pm = /\/project\/([^/?#]+)/.exec(location.pathname || "");
        const pid = pm ? pm[1] : helper?.projectId || null;
        const router = pid ? findRouter() : null;
        let navigatedSpa = false;
        if (router && pid) {
          await navigateSpa(router, ["/project", pid, "scene", sceneId]);
          for (let i = 0; i < 60; i++) {
            const onScene = (location.pathname || "").includes(
              `/scene/${sceneId}`
            );
            const hasSb = Boolean(document.querySelector("flow-scene-builder"));
            if (onScene && hasSb) {
              navigatedSpa = true;
              break;
            }
            await delay(100);
          }
        }
        if (navigatedSpa) {
          clearStore();
          await delay(250);
        } else if (pid) {
          return {
            ok: false,
            need_navigate: buildProjectUrl(pid, ["scene", sceneId]),
            scene_id: sceneId
          };
        } else {
          return {
            ok: false,
            error: "not_in_project_route",
            scene_id: sceneId
          };
        }
      }
      for (let i = 0; i < 40; i++) {
        if (document.querySelector(
          "flow-scene-timeline, .is-extend-mode, .extend-composing, button[aria-label='Add clip']"
        )) {
          break;
        }
        await delay(100);
      }
      const inExtendMode = () => Boolean(
        document.querySelector(
          ".is-extend-mode, .extend-composing, .extend-mode-chip"
        )
      );
      const findExtendBtn = () => Array.from(
        document.querySelectorAll('button, [role="button"], [role="tab"]')
      ).find((el) => {
        if (!isVisibleEnabled(el)) return false;
        const aria = (el.getAttribute("aria-label") || "").trim();
        const raw = elText(el);
        if (/redo extend|done editing/i.test(`${aria} ${raw}`)) return false;
        const tail = raw.split(/\r?\n/).map((s) => s.trim()).filter(Boolean).pop() || "";
        return /^(?:extend|prompt to extend)$/i.test(aria) || /^(?:extend|prompt to extend)$/i.test(raw) || /^(?:extend|prompt to extend)$/i.test(tail);
      }) || null;
      if (!inExtendMode()) {
        let extendBtn = findExtendBtn();
        if (!extendBtn) {
          const sb = document.querySelector("flow-scene-builder") || document;
          const clip = sb.querySelector(
            '[class*="clip"], [data-testid*="clip"], video'
          );
          if (clip instanceof HTMLElement) {
            clip.click();
            await delay(250);
          }
          for (let i = 0; i < 15; i++) {
            extendBtn = findExtendBtn();
            if (extendBtn) break;
            await delay(100);
          }
        }
        if (extendBtn) {
          extendBtn.click();
          await delay(300);
        }
        if (!inExtendMode()) {
          const addClipBtn = document.querySelector(
            'flow-scene-builder button[aria-label="Add clip"], flow-scene-timeline button[aria-label="Add clip"], button[aria-label="Add clip"]'
          );
          if (isVisibleEnabled(addClipBtn)) {
            if (!(runtimeState.ngLViewMap instanceof Map)) {
              await withLViewMapCapture(async () => {
                addClipBtn.click();
                await delay(250);
              });
            } else {
              addClipBtn.click();
              await delay(250);
            }
            const menuScope = document.querySelector(".extend-menu-panel") ?? document;
            const optCandidates = Array.from(
              menuScope.querySelectorAll(
                '.extend-clip-option button, .extend-clip-option [role="menuitem"], flow-menu-item.extend-clip-option, button, [role="menuitem"], [role="button"]'
              )
            );
            const extendOpt = optCandidates.find((el) => {
              if (el.getClientRects().length === 0) return false;
              const aria = (el.getAttribute("aria-label") || "").trim();
              const raw = elText(el);
              if (/redo extend|done editing|add clip/i.test(`${aria} ${raw}`)) {
                return false;
              }
              return /^(?:extend|prompt to extend)$/i.test(aria) || /^(?:extend|prompt to extend)$/i.test(raw) || Boolean(el.closest(".extend-clip-option"));
            });
            if (extendOpt) {
              const innerBtn = extendOpt.querySelector("button, [role='menuitem']") || extendOpt;
              if (!isVisibleEnabled(innerBtn) || !isVisibleEnabled(extendOpt)) {
                if (!(runtimeState.ngLViewMap instanceof Map)) {
                  await withLViewMapCapture(async () => {
                    await hoverProbe([extendOpt, innerBtn], 40);
                  });
                }
                const reason = readAngularTooltip(extendOpt) || readAngularTooltip(innerBtn) || "unavailable";
                return { ok: false, error: `extend_option_disabled:${reason}` };
              }
              innerBtn.click();
              for (let i = 0; i < 20; i++) {
                if (inExtendMode()) break;
                await delay(100);
              }
            }
          }
        }
      }
      if (!inExtendMode()) return { ok: false, error: "extend_mode_not_ready" };
      const composer = document.querySelector("flow-edit-video-prompt-box") ?? document.querySelector("flow-scene-builder");
      if (!composer) return { ok: false, error: "extend_composer_not_found" };
      let tb = null;
      for (let i = 0; i < 20; i++) {
        const textboxes = Array.from(
          composer.querySelectorAll(
            '.ProseMirror[contenteditable="true"], [role="textbox"][contenteditable="true"], textarea'
          )
        ).filter(
          (el) => el instanceof HTMLElement && el.getClientRects().length > 0 && !isDisabledProp(el)
        );
        tb = textboxes.find((el) => {
          const ctx = (el.getAttribute("aria-label") || el.getAttribute("placeholder") || elText(el.parentElement) || "").toLowerCase();
          return ctx.includes("extend");
        }) || textboxes[0] || null;
        if (tb) break;
        await delay(100);
      }
      if (!tb) return { ok: false, error: "extend_prompt_textbox_not_found" };
      const prompt = String(req?.prompt || "").trim();
      if (!prompt) return { ok: false, error: "extend_prompt_required" };
      const written = await writePromptBox(tb, prompt, {
        seeds: [composer.querySelector("flow-rich-text-editor"), composer],
        strictSync: true,
        trySettingsClick: false,
        hoverScopeSelector: "flow-scene-builder"
      });
      if (!written.ok) return { ok: false, error: "extend_prompt_not_written" };
      if (!inExtendMode()) return { ok: false, error: "extend_mode_changed" };
      let submitBtn = null;
      const exactSelector = 'button[aria-label="Start generation"]';
      const checkExtendWarning = () => {
        const w = findComposerWarning([composer, document], true);
        if (!w) return null;
        const prefix = w.kind === "credit" ? "extend_credit_quota_exceeded" : "extend_high_demand_warning";
        return {
          ok: false,
          error: `${prefix}:${w.detail}`,
          detail: w.detail
        };
      };
      for (let i = 0; i < 120; i++) {
        const exact = composer.querySelector(exactSelector);
        if (isVisibleEnabled(exact)) {
          submitBtn = exact;
          break;
        }
        const warning = checkExtendWarning();
        if (warning) return warning;
        if (exact && exact.getClientRects().length > 0) {
          await delay(100);
        } else {
          break;
        }
      }
      if (!submitBtn) {
        const warningAfter = checkExtendWarning();
        if (warningAfter) return warningAfter;
        const exactAfter = composer.querySelector(exactSelector);
        if (exactAfter && exactAfter.getClientRects().length > 0 && !isVisibleEnabled(exactAfter)) {
          const validatorDetail = runtimeState.promptState?.Ff?.N7a?.() || runtimeState.promptState?.lf?.jYa?.() || readAngularTooltip(exactAfter) || "";
          return validatorDetail ? {
            ok: false,
            error: `extend_start_generation_disabled:${validatorDetail}`,
            detail: validatorDetail
          } : { ok: false, error: "extend_start_generation_disabled" };
        }
        submitBtn = Array.from(composer.querySelectorAll('button, [role="button"]')).find(
          (b) => {
            if (b.tagName === "A" || !isVisibleEnabled(b)) return false;
            if (b.closest(
              'flow-credit-warning-button, flow-high-demand-warning-button, .cdk-overlay-pane, [role="menu"], [role="listbox"], nav, aside'
            )) {
              return false;
            }
            const lbl = (b.getAttribute("aria-label") || elText(b)).trim();
            if (/create tool|create with google flow|new project|done editing scene/i.test(
              lbl
            )) {
              return false;
            }
            return /\b(?:start generation|extend|generate)\b/i.test(lbl) || b.tagName === "BUTTON" && /\barrow_forward\b/i.test(lbl);
          }
        ) || null;
      }
      if (!submitBtn) {
        return { ok: false, error: "extend_submit_button_not_found" };
      }
      submitBtn.scrollIntoView({ block: "center", inline: "nearest" });
      await delay(40);
      const r = submitBtn.getBoundingClientRect();
      if (!(r.width > 0 && r.height > 0)) {
        return { ok: false, error: "extend_submit_button_zero_rect" };
      }
      const x = r.left + r.width / 2;
      const y = r.top + r.height / 2;
      if (!submitBtn.contains(document.elementFromPoint(x, y))) {
        return { ok: false, error: "extend_submit_button_obscured" };
      }
      return { ok: true, submit_point: { x, y } };
    }
    if (action === "poll_extend") {
      const busyDom = Boolean(
        document.querySelector(
          "flow-scene-timeline .is-extend-generating, flow-scene-timeline .pending-placeholder, flow-scene-timeline [aria-busy='true']"
        )
      );
      const scope = document.querySelector("flow-scene-builder") ?? document.body;
      const extendingText = Array.from(
        scope.querySelectorAll(
          '[class*="extend"], [class*="status"], [class*="progress"], [aria-live]'
        )
      ).some(
        (el) => !el.closest('[contenteditable="true"], textarea, input') && /\bExtending\b|Extending…/i.test(elText(el))
      );
      return { ok: true, extending: busyDom || extendingText };
    }
    if (action === "done_scene") {
      const findDoneBtn = () => document.querySelector('button[aria-label="Done editing scene"]') || Array.from(document.querySelectorAll('button, [role="button"]')).find(
        (el) => isVisibleEnabled(el) && /^done editing scene$/i.test(
          (el.getAttribute("aria-label") || elText(el)).trim()
        )
      ) || null;
      const doneBtn = findDoneBtn();
      if (isVisibleEnabled(doneBtn)) {
        doneBtn.click();
        for (let i = 0; i < 25; i++) {
          await delay(100);
          if (!location.pathname.includes("/scene/")) break;
        }
      }
      if (location.pathname.includes("/scene/")) {
        const pm = /\/project\/([^/?#]+)/.exec(location.pathname || "");
        const pid = pm ? pm[1] : null;
        const router = pid ? findRouter() : null;
        if (router && pid) {
          await navigateSpa(router, ["/project", pid]);
          for (let i = 0; i < 25; i++) {
            await delay(100);
            if (!location.pathname.includes("/scene/")) break;
          }
        }
      }
      const closed = !location.pathname.includes("/scene/");
      clearStore();
      return { ok: true, closed };
    }
    return { ok: false, error: `unknown_video_action:${action}` };
  }

  // ts/index.ts
  // solas: fetchMedia
  async function fetchMedia(u, expectedKind) {
    const kind = expectedKind ? String(expectedKind).toLowerCase() : "";
    const parsed = (() => {
      try {
        return new URL(u, location.href);
      } catch {
        return null;
      }
    })();
    const env = fifeEnv();
    const isDirectScheme = parsed?.protocol === "data:" || parsed?.protocol === "blob:";
    const isSignedCdn = Boolean(parsed && env.isSignedCdnHost(parsed));
    const modes = isSignedCdn || isDirectScheme ? ["omit"] : parsed && parsed.origin === location.origin ? ["same-origin", "include"] : ["include", "omit"];
    let r = null;
    let lastErr = null;
    for (const mode of modes) {
      try {
        const resp = await fetch(
          u,
          isSignedCdn ? { credentials: mode, referrerPolicy: "no-referrer" } : { credentials: mode }
        );
        if (resp.ok) {
          r = resp;
          break;
        }
        lastErr = new Error(`HTTP ${resp.status}`);
      } catch (err) {
        lastErr = err;
      }
    }
    if (!r) {
      throw lastErr instanceof Error ? lastErr : new Error(String(lastErr || "Media fetch failed"));
    }
    const ct = r.headers.get("content-type") || null;
    if (ct && /^\s*(?:text\/|application\/(?:json|xml|dash\+xml|xhtml\+xml|vnd\.apple\.mpegurl|x-mpegurl)|audio\/mpegurl)\b/i.test(
      ct
    )) {
      throw new Error(`Media URL returned non-media content-type: ${ct}`);
    }
    if (ct && kind === "video" && /^\s*(?:image|audio)\//i.test(ct)) {
      throw new Error(`Media URL returned non-video content-type: ${ct}`);
    }
    if (ct && kind === "audio" && /^\s*(?:image|video)\//i.test(ct)) {
      throw new Error(`Media URL returned non-audio content-type: ${ct}`);
    }
    if (ct && (kind === "image" || kind === "character") && /^\s*(?:video|audio)\//i.test(ct)) {
      throw new Error(`Media URL returned non-image content-type: ${ct}`);
    }
    const buf = await r.arrayBuffer();
    const bytes = new Uint8Array(buf);
    if (bytes.length === 0) {
      throw new Error("Media URL returned empty body");
    }
    const chunks = [];
    const chunk = 16384;
    for (let i = 0; i < bytes.length; i += chunk) {
      chunks.push(String.fromCharCode(...bytes.subarray(i, i + chunk)));
    }
    return {
      b64: btoa(chunks.join("")),
      contentType: ct,
      disposition: r.headers.get("content-disposition") || null
    };
  }
  // ts/solas_configure_composer.ts — configura o compositor pela UI atual (dropdowns/toggles) e lê de volta.
  async function configureComposer(cfg) {
    const norm = (s) => String(s || "").normalize("NFKD").toLowerCase().replace(/arrow_drop_down|crop_[a-z0-9_]+/g, " ").replace(/[^a-z0-9.:]+/g, " ").trim();
    const textOf = (el) => norm((el?.innerText || el?.textContent || "").split("\n").filter((t) => !/^(arrow_drop_down|crop_[\w]+|image|videocam|info|crop_free|chrome_extension)$/.test(t.trim())).join(" "));
    const visible = (el) => el instanceof HTMLElement && el.getClientRects().length > 0;
    const settingsEl = () => document.querySelector("flow-prompt-box-settings");
    const trigger = () => document.querySelector('button[aria-label="Settings trigger"]');
    const closeMenus = async () => {
      for (let i = 0; i < 4 && menuItems().length; i += 1) {
        const bd = Array.from(document.querySelectorAll(".cdk-overlay-backdrop")).pop();
        if (!bd) break;
        bd.click();
        await delay(220);
      }
    };
    const openSettings = async () => {
      if (settingsEl()) return true;
      const t = trigger();
      if (!visible(t)) return false;
      t.click();
      for (let i = 0; i < 15 && !settingsEl(); i += 1) await delay(100);
      return Boolean(settingsEl());
    };
    const group = (label) => settingsEl()?.querySelector(`flow-toggles[aria-label="${label}"]`) || null;
    const groupOptions = (label) => Array.from(group(label)?.querySelectorAll('button[role="radio"]') || []).map((b) => ({ el: b, text: textOf(b), on: b.getAttribute("aria-checked") === "true" }));
    const groupValue = (label) => groupOptions(label).find((o) => o.on)?.text ?? null;
    const setGroup = async (label, match) => {
      const opt = groupOptions(label).find((o) => match(o.text));
      if (!opt) return false;
      if (!opt.on) { opt.el.click(); await delay(200); }
      return true;
    };
    const menuItems = () => {
      const pane = Array.from(document.querySelectorAll(".cdk-overlay-pane")).reverse().find((p) => p.querySelector('[role="menuitem"],[role="menuitemradio"]'));
      return Array.from(pane?.querySelectorAll('[role="menuitem"],[role="menuitemradio"]') || []).map((el) => ({ el, text: textOf(el), label: (el.innerText || "").split(/\n/).filter((t) => t.trim() && !/^(arrow_drop_down|check)$/.test(t.trim())).join(" ").replace(/^[^\p{L}\p{N}]+/u, "").trim(), on: el.getAttribute("aria-checked") === "true", disabled: el.disabled || el.getAttribute("aria-disabled") === "true" }));
    };
    const openMenu = async (btn) => {
      if (!visible(btn)) return [];
      btn.click();
      let items = [];
      for (let i = 0; i < 15 && !(items = menuItems()).length; i += 1) await delay(80);
      return items;
    };
    const ratioOf = (t) => (/(\d+:\d+)/.exec(t) || [])[1] || null;
    const aspectBtn = () => settingsEl()?.querySelector('button[aria-label^="Aspect ratio"]') || null;
    const modelBtn = () => settingsEl()?.querySelector('button[aria-label="Select model family"]') || null;
    const readState = () => {
      const s = settingsEl();
      if (!s) return null;
      const mode = groupValue("Mode");
      const ab = aspectBtn();
      const aspect = ab ? ratioOf(ab.getAttribute("aria-label") || ab.innerText) : ratioOf(groupValue("Aspect ratio") || "");
      const mb = modelBtn();
      const len = s.querySelector('input[aria-label="Length"]');
      return {
        mode: mode ? (/video/.test(mode) ? "video" : "image") : null,
        aspect,
        model: mb ? (mb.innerText || "").split("\n").filter((t) => t.trim() && t.trim() !== "arrow_drop_down").join(" ").replace(/^[^\p{L}\p{N}]+/u, "").trim() : null,
        count: (/(\d+)/.exec(groupValue("Output count") || "") || [])[1] ? Number(/(\d+)/.exec(groupValue("Output count"))[1]) : null,
        resolution: groupValue("Video resolution"),
        video_type: groupValue("Video type"),
        duration: len ? String(len.value || "").trim() || null : null
      };
    };
    const QUALIFIERS = new Set(["lite", "flash", "fast", "fastest", "quality", "pro", "ultra", "preview", "mini"]);
    const pickModel = (items, wanted) => {
      const w = norm(wanted).replace(/\s*-\s*/g, " ");
      const exact = items.filter((i) => i.text === w);
      if (exact.length === 1) return exact[0];
      const wt = w.split(" ");
      const sup = items.filter((i) => {
        const it = i.text.split(" ");
        return wt.every((t) => it.includes(t)) && it.filter((t) => !wt.includes(t)).every((t) => !QUALIFIERS.has(t));
      });
      return sup.length === 1 ? sup[0] : null;
    };
    const ASPECT_ALIAS = { landscape: "16:9", widescreen: "16:9", portrait: "9:16", vertical: "9:16", square: "1:1" };
    const wantMode = String(cfg.mode || "image").toLowerCase() === "video" ? "video" : "image";
    const wantAspect = cfg.aspect ? (ASPECT_ALIAS[String(cfg.aspect).toLowerCase().trim()] || String(cfg.aspect).trim()) : null;
    const notes = [];
    const avail = { models: null, aspects: null };
    try {
      for (let i = 0; i < 4 && !settingsEl(); i += 1) {
        const bd = Array.from(document.querySelectorAll(".cdk-overlay-backdrop")).pop();
        if (!bd) break;
        bd.click();
        await delay(220);
      }
      if (!(await openSettings())) {
        const lang = document.documentElement.lang || "?";
        return { ok: false, error: `settings_not_found (lang=${lang})`, requested: cfg, found: null, available: avail };
      }
      await closeMenus();
      if (!(await setGroup("Mode", (t) => (wantMode === "video" ? /video/ : /image/).test(t)))) notes.push("mode_group_missing");
      await delay(250);
      if (wantMode === "video" && cfg.video_type) {
        const vt = /ingredient/i.test(cfg.video_type) ? /ingredient/ : /frame/;
        await setGroup("Video type", (t) => vt.test(t));
      }
      if (cfg.model) {
        const items = await openMenu(modelBtn());
        avail.models = items.map((i) => i.label);
        const hit = pickModel(items, cfg.model);
        if (hit && !hit.disabled) { hit.el.click(); await delay(300); }
        await closeMenus();
      }
      if (wantAspect) {
        if (aspectBtn()) {
          const items = await openMenu(aspectBtn());
          avail.aspects = items.map((i) => ratioOf(i.text)).filter(Boolean);
          const hit = items.find((i) => ratioOf(i.text) === wantAspect);
          if (hit && !hit.disabled) { hit.el.click(); await delay(250); }
          await closeMenus();
        } else {
          avail.aspects = groupOptions("Aspect ratio").map((o) => ratioOf(o.text)).filter(Boolean);
          await setGroup("Aspect ratio", (t) => ratioOf(t) === wantAspect);
        }
      }
      if (wantMode === "video" && cfg.resolution) {
        const r = norm(cfg.resolution);
        await setGroup("Video resolution", (t) => t.split(" ")[0] === r);
      }
      if (wantMode === "video" && cfg.duration) {
        const secs = Number.parseInt(String(cfg.duration).replace(/s$/i, ""), 10);
        if (Number.isFinite(secs)) { try { await setLengthSlider(secs, settingsEl()); await delay(200); } catch { notes.push("duration_failed"); } }
      }
      if (cfg.count != null) await setGroup("Output count", (t) => t === `x${Number(cfg.count)}`);
      await delay(250);
      const found = readState();
      if (!avail.models && found) {
        const items = await openMenu(modelBtn());
        avail.models = items.map((i) => i.label);
        await closeMenus();
      }
      if (cfg.list && found && !avail.aspects) {
        if (aspectBtn()) {
          avail.aspects = (await openMenu(aspectBtn())).map((i) => ratioOf(i.text)).filter(Boolean);
          await closeMenus();
        } else avail.aspects = groupOptions("Aspect ratio").map((o) => ratioOf(o.text)).filter(Boolean);
      }
      const mism = [];
      if (!found) mism.push("settings_closed");
      else {
        if (found.mode !== wantMode) mism.push("mode");
        if (wantAspect && found.aspect !== wantAspect) mism.push("aspect");
        if (cfg.model) {
          const fm = norm(found.model);
          const wm = pickModel([{ text: fm }], cfg.model);
          if (!wm) mism.push("model");
        }
        if (cfg.count != null && found.count !== Number(cfg.count)) mism.push("count");
        if (wantMode === "video" && cfg.resolution && !(found.resolution || "").startsWith(norm(cfg.resolution))) mism.push("resolution");
        if (wantMode === "video" && cfg.duration && found.duration && String(Number.parseInt(cfg.duration, 10)) !== String(Number.parseInt(found.duration, 10))) mism.push("duration");
      }
      return { ok: mism.length === 0, mismatch: mism, requested: { mode: wantMode, model: cfg.model || null, aspect: wantAspect, count: cfg.count ?? null, resolution: cfg.resolution || null, duration: cfg.duration || null }, found, available: avail, notes };
    } finally {
      await closeMenus();
      if (settingsEl()) {
        try { await closeSettingsAndMenus(); } catch { }
        if (settingsEl()) { const t = trigger(); if (visible(t)) { t.click(); await delay(150); } }
      }
    }
  }
  /** Resumo do botão de configurações do compositor (ex.: "Nano Banana 3 · 16:9 · x1"). */
  function composerSummary() {
    const t = document.querySelector('button[aria-label="Settings trigger"]');
    return t ? (t.innerText || "").replace(/\s*\n\s*/g, " · ") : null;
  }
  /** Varre o tile do store atrás do nome do modelo usado (metadados do Flow). */
  function tileModel(id, dump) {
    const t = runtimeState.store?.getTileMap?.()?.get(String(id));
    if (!t) return { ok: false, error: "tile_not_found" };
    const re = /(nano[\s_-]*banana[\w\s.\-]*|veo[\s_-]*\d[\w\s.\-]*|omni[\s_-]*\d[\w\s.\-]*|imagen[\s_-]*\d[\w\s.\-]*|gem_pix[\w.\-]*|gemini[\w\s.\-]*image[\w.\-]*)/i;
    const seen = new Set();
    const hits = [];
    const walk = (o, d) => {
      if (!o || d > 6 || seen.has(o) || hits.length > 8) return;
      if (typeof o === "string") { const m = re.exec(o); if (m && o.length < 120) hits.push(o); return; }
      if (typeof o !== "object" || o instanceof Node) return;
      seen.add(o);
      for (const k of Object.keys(o).slice(0, 60)) { try { walk(o[k], d + 1); } catch { } }
    };
    walk(t, 0);
    const media = findMediaContainer(t)?.[1] || t.Vb || t.Fb || t.fb || null;
    const codes = [];
    let refs = 0;
    const seen3 = new Set();
    const w3 = (o, d) => {
      if (o == null || d > 4) return;
      if (typeof o === "string") {
        if (o === "REFERENCE") refs += 1;
        else if (/^[A-Z][A-Z0-9]+(?:_[A-Z0-9]+)+$/.test(o) && !/^(?:IMAGE|VIDEO|AUDIO|MEDIA|ASPECT|TILE)_/.test(o)) codes.push(o);
        return;
      }
      if (typeof o !== "object" || o instanceof Node || seen3.has(o)) return;
      seen3.add(o);
      for (const k of Object.keys(o).slice(0, 60)) { try { w3(o[k], d + 1); } catch { } }
    };
    w3(media, 0);
    const ar = typeof media?.aspectRatio === "number" ? media.aspectRatio : null;
    if (dump) {
      const out = [];
      const seen2 = new Set();
      const w2 = (o, d, p) => {
        if (o == null || d > 6 || out.length > 300) return;
        if (typeof o === "string" || typeof o === "number") { if (String(o).length < 80) out.push(p + "=" + o); return; }
        if (typeof o !== "object" || o instanceof Node || seen2.has(o)) return;
        seen2.add(o);
        for (const k of Object.keys(o).slice(0, 60)) { try { w2(o[k], d + 1, p + "." + k); } catch { } }
      };
      w2(t, 0, "t");
      return { ok: true, models: [...new Set(hits)], codes: [...new Set(codes)], aspect_ratio: ar, references: refs, dump: out };
    }
    return { ok: true, models: [...new Set(hits)], codes: [...new Set(codes)], aspect_ratio: ar, references: refs };
  }
  if (!window.__flowMcp) {
    window.__flowMcp = {
      fetchMedia,
      checkAuth,
      buildLabel: readBuildLabel,
      probeBuild,
      probeStore,
      locatePoint,
      tileDomOp,
      discoverStore,
      readStoreSnapshot,
      projectNav,
      projectsOp,
      assetOps,
      trashAssetOp,
      stageMediaFiles,
      projectUpload,
      agentAllocate,
      agentBound,
      agentBusy,
      agentOp,
      agentPrototype,
      agentStatus,
      bindAgent,
      bindAngularViews,
      collectionOps,
      bindProjectStore,
      projectStoreStatus,
      beginMediaRead,
      readMediaChunk,
      closeMediaRead,
      resolveVideoUrl,
      setupGeneration,
      configureComposer,
      composerSummary,
      tileModel,
      attachIngredients,
      uploadUiAction,
      openEditAsset,
      submitGeneration,
      sceneOp,
      videoOp,
      characterOp,
      characterBioOp,
      characterVoiceOp,
      characterMediaOp,
      characterExtraOp
    };
  }
})();
