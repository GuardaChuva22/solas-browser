// Only evaluated in SolasObservation. Never parse active markup or execute page code.
(function devtools(p) {
  'use strict';
  const fail = message => { throw new Error(message); };
  const secret = /(?:bearer\s+|(?:password|senha|api[_-]?key|token|cookie|secret|authorization|session|csrf|nonce|jwt|credential|private.key)\b\s*["':= ]|(?:sk-|ghp_|AKIA|eyJ)[\w.-]{8}|[\w+/=-]{32,}|https?:\/\/\S*[@?#])/i;
  const clean = (s, max=512) => secret.test(s) ? '[oculto]' : String(s).slice(0,max);
  const protectedNode = 'input,textarea,select,option,[contenteditable],[autocomplete],[role=textbox],[type=password],[data-secret],[data-token],[data-password],[data-api-key]';
  const blocked = 'script,style,noscript,iframe,object,embed,template,meta,link,base';
  const attr = /^(?:class|title|aria-label|aria-description|aria-hidden|dir|lang|alt|role)$/;
  const tags = /^(?:div|span|p|strong|em|b|i|small|h[1-6]|ul|ol|li|section|article|aside|header|footer|main|br|mark|code|pre|blockquote|sub|sup|u|s)$/;
  const properties = /^(?:(?:min-|max-)?(?:height|width)|background-color|color|font(?:-size|-style|-weight|-family)?|line-height|letter-spacing|word-spacing|display|visibility|opacity|overflow(?:-[xy])?|position|inset|top|left|right|bottom|z-index|text-(?:align|transform|decoration|shadow|indent)|white-space|(?:padding|margin)(?:-(?:top|left|right|bottom|inline|block))?|border(?:-(?:top|left|right|bottom|radius|style|width|color))?|outline|box-shadow|box-sizing|transform(?:-origin)?|(?:row-|column-)?gap|flex(?:-direction|-wrap|-grow|-shrink|-basis)?|(?:justify|align)-(?:items|content|self)|grid-template-(?:rows|columns)|object-fit)$/;
  const simple = /^(?:[.#]?[a-zA-Z_][\w-]*)(?:[ >.#]+[a-zA-Z_][\w-]*)*$/;
  const unique = selector => {
    let nodes;
    try { nodes = document.querySelectorAll(selector); } catch { fail('Seletor inválido.'); }
    if (!nodes.length) fail('Nenhum elemento corresponde ao seletor. Confira com html ou observe.');
    if (nodes.length > 1) fail('O seletor encontrou '+nodes.length+' elementos. Use um seletor CSS único.');
    return nodes[0];
  };
  const escape = s => s.replaceAll('&','&amp;').replaceAll('"','&quot;').replaceAll('<','&lt;').replaceAll('>','&gt;');
  const allowedAttr = n => attr.test(n) || /^(?:id|width|height|colspan|rowspan|type|hidden|disabled|tabindex|for|aria-expanded|aria-checked)$/.test(n);
  function declarations(style) {
    const out = {};
    for (const k of style) {
      const value = style.getPropertyValue(k);
      if (k.startsWith('--') || k==='content' || /(?:url|image|image-set|var|attr)\s*\(|\\|@/i.test(value)) continue;
      out[k] = clean(value) + (style.getPropertyPriority(k) ? ' !important' : '');
    }
    return out;
  }
  // Serialize from an allowlist, before pagination. Never clone script data, form state or URLs.
  function html(root) {
    let count=0, size=0;
    const chunks=[];
    const push = s => {
      if ((size+=s.length)>4000000) fail('HTML acima de 4 milhões de caracteres. Selecione um trecho.');
      chunks.push(s);
    };
    function visit(el, depth) {
      if (++count>100000 || depth>300) fail('Árvore extensa. Selecione um trecho.');
      if (el.nodeType===3) return push(escape(clean(el.data,el.length)));
      if (el.nodeType!==1 || el.namespaceURI!=='http://www.w3.org/1999/xhtml' || !/^[a-z][a-z0-9-]*$/.test(el.localName)) return;
      const name=el.localName;
      push('<'+name);
      if (!el.matches(blocked+','+protectedNode)) {
        for (const a of el.attributes) {
          if (allowedAttr(a.name)) push(' '+a.name+'="'+escape(clean(a.value))+'"');
          if (a.name==='style') push(' style="'+escape(Object.entries(declarations(el.style)).map(([k,v])=>k+': '+v).join('; '))+'"');
        }
      }
      push('>');
      if (/^(?:area|base|br|col|embed|hr|img|input|link|meta|source|track|wbr)$/.test(name)) return;
      if (el.matches(blocked+','+protectedNode)) push('[oculto]');
      else for (const child of el.childNodes) visit(child,depth+1);
      push('</'+name+'>');
    }
    visit(root,0);
    return chunks.join('');
  }
  // Restricted fragment grammar built with DOM APIs. No innerHTML sink, URLs or custom elements.
  function fragment(value) {
    const root=document.createDocumentFragment(), stack=[root];
    for (const token of value.match(/<[^>]*>|[^<]+|</g)||[]) {
      const parent=stack.at(-1);
      if (!token.startsWith('<')) {
        parent.append(token.replace(/&(lt|gt|amp|quot);/g,(_,n)=>({lt:'<',gt:'>',amp:'&',quot:'"'})[n]));
        continue;
      }
      const m=/^<(\/?)([a-z1-6]+)((?:\s+(?:class|title|aria-label)="[^"<>]*")*)\s*>$/.exec(token);
      if (!m || !tags.test(m[2]) || stack.length>32) fail('HTML visual inválido. Use tags simples e atributos com aspas duplas.');
      if (m[1]) {
        if (m[3] || stack.length===1 || stack.pop().localName!==m[2]) fail('Fechamento de tag inválido.');
      } else {
        const node=document.createElement(m[2]);
        for(const [,k,v] of m[3].matchAll(/([\w-]+)="([^"]*)"/g)) node.setAttribute(k,v);
        parent.append(node);
        if (m[2]!=='br') stack.push(node);
      }
    }
    if(stack.length!==1) fail('Feche as tags HTML.');
    return root;
  }
  const page = (content,n) => {
    const offset=p.offset||0;
    // Avoid splitting a surrogate pair at a transport boundary.
    let end=offset+n;
    if (typeof content==='string' && /[\uD800-\uDBFF]/.test(content[end-1])) end--;
    return {content:content.slice(offset,end),total:content.length,next:end<content.length?end:null};
  };
  const layout = el => {
    const r=el.getBoundingClientRect(), s=getComputedStyle(el);
    return {rect:[r.x,r.y,r.width,r.height],client:[el.clientWidth,el.clientHeight],
      scroll:[el.scrollWidth,el.scrollHeight],margin:s.margin,padding:s.padding,border:s.borderWidth,
      display:s.display,position:s.position,boxSizing:s.boxSizing};
  };
  const viewport = () => ({viewport:[innerWidth,innerHeight],pageWidth:document.documentElement.scrollWidth,
    overflowX:document.documentElement.scrollWidth>innerWidth,element:p.selector?layout(unique(p.selector)):undefined});
  try {
    const a=p.action;
    if(a==='viewport') return viewport();
    if(a==='visual_check') {
      if(document.querySelector('iframe,embed,object,canvas,video,input[type=password],input[autocomplete*="cc-" i],input[autocomplete*="one-time-code" i],[contenteditable],[data-secret],[data-token],[data-password],[data-api-key]') ||
         Array.from(document.querySelectorAll('input,textarea')).some(el=>el.type!=='hidden' && el.value) ||
         secret.test(document.body?.innerText||'')) fail('Captura bloqueada por conteúdo possivelmente sensível ou incorporado.');
      return viewport();
    }
    if(a==='storage') return (async()=>{
      async function count(fn) { try { return await fn(); } catch { return null; } }
      const estimate=await count(()=>navigator.storage.estimate());
      return {localItems:await count(()=>localStorage.length),sessionItems:await count(()=>sessionStorage.length),
        databases:await count(async()=>(await indexedDB.databases()).length),
        caches:await count(async()=>(await caches.keys()).length),usageBytes:estimate?.usage,quotaBytes:estimate?.quota,
        cacheBytes:estimate?.usageDetails?.caches};
    })();
    if(a==='performance') {
      const nav=performance.getEntriesByType('navigation')[0]||{}, res=performance.getEntriesByType('resource');
      return {...viewport(),nodes:document.getElementsByTagName('*').length,ttfbMs:nav.responseStart,
        domReadyMs:nav.domContentLoadedEventEnd,loadMs:nav.loadEventEnd,resources:res.length,
        transferredBytes:res.reduce((n,e)=>n+e.transferSize,0),cached:res.filter(e=>!e.transferSize&&e.decodedBodySize).length,
        paints:performance.getEntriesByType('paint').map(e=>[e.name,e.startTime]),
        slowest:res.sort((a,b)=>b.duration-a.duration).slice(0,10).map(e=>({type:e.initiatorType,ms:e.duration,bytes:e.transferSize}))};
    }
    if(['html','export_html','inspect','styles','rules'].includes(a)) {
      const el=p.selector?unique(p.selector):document.documentElement;
      if(el.parentElement?.closest(blocked+','+protectedNode)) fail('Área protegida.');
      if(a==='html'||a==='export_html') return page(html(el),16000);
      if(el.matches(blocked+','+protectedNode)) fail('Área protegida.');
      if(a==='inspect') return {tag:el.localName,layout:layout(el),parent:el.parentElement?.localName,
        ...page(Array.from(el.children,c=>c.matches(blocked+','+protectedNode)?{tag:c.localName,protected:true}:
          {tag:c.localName,id:clean(c.id),classes:clean(c.getAttribute('class')||''),children:c.childElementCount}),75)};
      if(a==='styles') {
        const css=getComputedStyle(el);
        return {layout:layout(el),...page(Array.from(css).filter(k=>!k.startsWith('--')).map(k=>{
          const v=css.getPropertyValue(k);
          return [k,/url\(|image-set\(|\\|@/i.test(v)||k==='content'?'[oculto]':clean(v)];
        }),100)};
      }
      const rules=[]; let inaccessible=0, scanned=0;
      function walk(sheet,conditions=[]) {
        if(sheet.disabled || conditions.length>10) return;
        let list;
        try { list=sheet.cssRules; } catch { inaccessible++;return; }
        for(const rule of list) {
          if(++scanned>15000) return;
          if(rule.selectorText && rule.style && el.matches(rule.selectorText))
            rules.push({selector:clean(rule.selectorText.replace(/\[[^\]]*\]/g,'[…]')),conditions,style:declarations(rule.style)});
          if(rule.styleSheet) walk(rule.styleSheet,conditions);
          if(rule.cssRules) {
            const active=rule instanceof CSSMediaRule ? matchMedia(rule.conditionText).matches :
              rule instanceof CSSSupportsRule ? CSS.supports(rule.conditionText) : undefined;
            walk(rule,[...conditions,{condition:clean(rule.conditionText||'group'),active}]);
          }
        }
      }
      for(const sheet of [...document.styleSheets,...document.adoptedStyleSheets]) walk(sheet);
      return {inline:declarations(el.style),inaccessible,limited:scanned>15000,...page(rules,25)};
    }
    let s=globalThis.__solasEdits;
    if (!s || s.session!==p.session || s.url!==location.href)
      s=globalThis.__solasEdits={session:p.session,url:location.href,past:[],future:[]};
    const status=()=>({undo:s.past.length,redo:s.future.length,edits:s.past.map(x=>x.op)});
    function change(op) {
      if(s.past.length>=40) fail('Limite de 40 edições. Desfaça ou recarregue.');
      const {selector,kind,name,value}=op, el=unique(selector);
      if(!(el instanceof HTMLElement) || !el.closest('body') || el.closest(blocked+','+protectedNode) ||
         el.localName.includes('-') || el.hasAttribute('is') || secret.test(selector) || secret.test(value||''))
        fail('Alvo protegido ou conteúdo sensível.');
      const old=el.outerHTML;
      if(old.length>150000 || secret.test(old) && kind!=='css') fail('Escolha um alvo menor e sem dados privados.');
      let set, before, after;
      if(kind==='css') {
        if(!properties.test(name) || value!=null && (!/^[\w\s.,%#()+-]{1,256}$/.test(value) ||
           /(?:url|image|var|env|attr|expression|paint)\s*\(/i.test(value) || !CSS.supports(name,value))) fail('Propriedade ou valor CSS bloqueado.');
        before=el.getAttribute('style');
        set=v=>v===null?el.removeAttribute('style'):el.setAttribute('style',v);
        if(value===null) el.style.removeProperty(name); else el.style.setProperty(name,value,'important');
        after=el.getAttribute('style');
      } else if(kind==='attribute') {
        if(!attr.test(name)||value?.length>512) fail('Atributo bloqueado.');
        before=el.getAttribute(name); after=value;
        set=v=>v===null?el.removeAttribute(name):el.setAttribute(name,v);
        set(after);
      } else {
        if(!['text','html'].includes(kind)||typeof value!=='string'||!tags.test(el.localName) ||
           Array.from(el.querySelectorAll('*')).some(c=>!tags.test(c.localName)||c.hasAttribute('is')||c.matches(protectedNode)))
          fail('Escolha um contêiner de texto simples.');
        before=Array.from(el.childNodes);
        after=kind==='text'?[document.createTextNode(value)]:Array.from(fragment(value).childNodes);
        set=v=>el.replaceChildren(...v);
        set(after);
      }
      const updated=el.outerHTML;
      s.past.push({op,el,old,updated,undo:()=>set(before),redo:()=>set(after)});
      s.future=[];
    }
    function move(undo) {
      const from=undo?s.past:s.future, item=from.at(-1);
      if(!item) fail('Histórico vazio.');
      if(!item.el.isConnected || item.el.outerHTML!==(undo?item.updated:item.old)) fail('Página mudou. Histórico interrompido.');
      if(undo) item.undo(); else item.redo();
      from.pop(); (undo?s.future:s.past).push(item);
    }
    if(a==='edit') change(p.op);
    else if(a==='undo'||a==='redo') move(a==='undo');
    else if(a==='reset') {while(s.past.length) move(true);}
    else if(a==='replay') {
      if(s.past.length) fail('Já há edições nesta página.');
      try { for(const op of p.operations) change(op); }
      catch(e) {while(s.past.length) move(true); s.future=[]; throw e;}
    } else if(a==='export_css'||a==='project') {
      const lines=[], skipped=[];
      for(const [index,{op}] of s.past.entries()) {
        if(op.kind!=='css') continue;
        if(s.past.slice(index+1).some(x=>x.op.kind==='css' && x.op.selector===op.selector && x.op.name===op.name)) continue;
        if(!simple.test(op.selector)||op.value===null) {skipped.push(op.selector);continue;}
        lines.push(op.selector+' { '+op.name+': '+op.value+' !important; }');
      }
      const css=lines.join('\n');
      if(a==='export_css') return {css,skipped};
      const last=s.past.at(-1);
      if(last && (!last.el.isConnected || last.el.outerHTML!==last.updated)) fail('Página mudou. Edite novamente.');
      const safe=last && [last.old,last.updated].every(t=>t.length<=32000 && !secret.test(t) &&
        !/<(?!\/?(?:div|span|p|b|i|em|strong|h[1-6]|small|section|article|ul|ol|li|br|main|header|footer|mark|pre|code)\b)|\son\w+\s*=|(?:src|href|url|data-|nonce|value=|javascript:)|[{}\x60$]|<%/i.test(t));
      return {css,skipped,old:safe?last.old:null,updated:safe?last.updated:null};
    } else if(a!=='history') fail('Ação inválida.');
    return status();
  } catch(e) { return {error:e instanceof Error && e.constructor===Error ? e.message : 'Documento incompatível ou protegido.'}; }
})
