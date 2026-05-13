// Mini-C Compiler Suite — Frontend Application
const invoke = (window.__TAURI__?.core?.invoke) || (async (cmd, args) => {
  console.warn(`Tauri invoke not available: ${cmd}`, args);
  throw new Error('Not running in Tauri environment');
});

// ── State ──
let currentPage = 'ide';
let traceSteps = [], traceIdx = 0;
let cfgZoom = 1;

// ── Navigation ──
document.querySelectorAll('.nav-item').forEach(btn => {
  btn.addEventListener('click', () => {
    document.querySelectorAll('.nav-item').forEach(b => b.classList.remove('active'));
    btn.classList.add('active');
    const page = btn.dataset.page;
    document.querySelectorAll('.page').forEach(p => p.classList.remove('active'));
    document.getElementById('page-' + page).classList.add('active');
    const titles = { ide: 'IDE & Visualizer', 'log-scanner': '4.1 Log Scanner', 'ir-converter': '4.2 IR Converter' };
    document.getElementById('page-title').textContent = titles[page] || '';
    currentPage = page;
  });
});

// ── Tab System ──
function setupTabs(containerSel) {
  const container = document.querySelector(containerSel) || document;
  container.querySelectorAll('.tab-bar, .page-tabs').forEach(bar => {
    bar.querySelectorAll('.tab').forEach(tab => {
      tab.addEventListener('click', () => {
        const parent = tab.closest('.page, .tab-content, #page-container');
        const barTabs = bar.querySelectorAll('.tab');
        barTabs.forEach(t => t.classList.remove('active'));
        tab.classList.add('active');
        const tabId = 'tab-' + tab.dataset.tab;
        // Find sibling tab-contents
        const tabBar = tab.parentElement;
        let sibling = tabBar.nextElementSibling;
        while (sibling) {
          if (sibling.classList.contains('tab-content')) {
            sibling.classList.toggle('active', sibling.id === tabId);
          }
          sibling = sibling.nextElementSibling;
        }
      });
    });
  });
}
setupTabs('body');

// ── Syntax Highlighting & Squigglies ──
let currentErrors = [];

function highlight(code) {
  let html = '';
  const regex = /(\/\/[^\n]*|"[^"]*"|'[^']*'|\b(?:if|else|while|do|for|return|break|continue|print|input|const)\b|\b(?:int|float|void|char)\b|\b[a-zA-Z_]\w*(?=\s*\()|\b\d+(?:\.\d+)?\b|[+\-*/%=<>!&|]+)/g;
  
  let lastIdx = 0;
  let match;
  while ((match = regex.exec(code)) !== null) {
    const text = code.substring(lastIdx, match.index).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
    html += text;
    
    let token = match[0];
    const safeToken = token.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
    let spanClass = '';
    
    if (token.startsWith('//')) spanClass = 'syn-cmt';
    else if (token.startsWith('"') || token.startsWith("'")) spanClass = 'syn-str';
    else if (/^(if|else|while|do|for|return|break|continue|print|input|const)$/.test(token)) spanClass = 'syn-kw';
    else if (/^(int|float|void|char)$/.test(token)) spanClass = 'syn-type';
    else if (/^[a-zA-Z_]\w*$/.test(token)) spanClass = 'syn-fn';
    else if (/^\d/.test(token)) spanClass = 'syn-num';
    else if (/^[+\-*/%=<>!&|]+$/.test(token)) spanClass = 'syn-op';
    
    // Check if there is an error in this token (Semantic or parsing)
    // To do this simply, we see if the token line/col or string matches any error.
    let isError = false;
    let errorMsg = '';
    
    // We compute line and col for the start of the token
    const prefix = code.substring(0, match.index);
    const line = prefix.split('\n').length;
    
    for (const err of currentErrors) {
      // Lex/Parse error matches line number exactly
      if (err.line === line && err.isSyntax) {
         isError = true; errorMsg = err.msg; break;
      }
      // Semantic errors might not have line number, match by token word if it's an identifier or function
      if (!err.isSyntax && (spanClass === '' || spanClass === 'syn-fn' || spanClass === 'syn-kw')) {
         if (err.msg.includes(`'${token}'`) || err.msg.includes(` ${token} `)) {
            isError = true; errorMsg = err.msg; break;
         }
      }
    }
    
    if (isError) {
      html += `<span class="${spanClass} error-squiggly" title="${errorMsg.replace(/"/g, '&quot;')}">${safeToken}</span>`;
    } else if (spanClass) {
      html += `<span class="${spanClass}">${safeToken}</span>`;
    } else {
      html += safeToken;
    }
    
    lastIdx = regex.lastIndex;
  }
  
  html += code.substring(lastIdx).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
  return html;
}

// ── Code Editor ──
const editor = document.getElementById('code-editor');
const highlightEl = document.getElementById('code-highlight');
const lineNums = document.getElementById('line-numbers');

function updateEditor() {
  const code = editor.value;
  highlightEl.innerHTML = highlight(code) + '\n';
  const lines = code.split('\n');
  const curLine = editor.value.substring(0, editor.selectionStart).split('\n').length;
  lineNums.innerHTML = lines.map((_, i) => `<div${i + 1 === curLine ? ' class="current"' : ''}>${i + 1}</div>`).join('');
  highlightEl.scrollTop = editor.scrollTop;
  highlightEl.scrollLeft = editor.scrollLeft;
  const col = editor.selectionStart - code.lastIndexOf('\n', editor.selectionStart - 1);
  document.getElementById('cursor-pos').textContent = `Ln ${curLine}, Col ${col}`;
  document.getElementById('file-modified').textContent = editor.dataset.original !== code ? '●' : '';
  realTimeCheck();
}

let checkTimeout;
function realTimeCheck() {
  clearTimeout(checkTimeout);
  checkTimeout = setTimeout(async () => {
    try {
      const r = await invoke('compile_run', { source: editor.value });
      if (r.success) {
        setProblems([]);
        setStatus('无错误');
        currentErrors = [];
      } else {
        const errors = r.stderr.split('\n').filter(l => l.trim());
        setProblems(errors);
        setStatus('发现错误');
        
        currentErrors = errors.map(e => {
            const m = e.match(/at (\d+):(\d+): (.*)/);
            if (m) return { isSyntax: true, line: parseInt(m[1]), col: parseInt(m[2]), msg: e };
            return { isSyntax: false, msg: e };
        });
      }
      // Re-highlight to show squigglies without moving cursor
      highlightEl.innerHTML = highlight(editor.value) + '\n';
    } catch (e) {}
  }, 600);
}

// Auto-complete variables & functions
let autocompletePopup = document.createElement('div');
autocompletePopup.className = 'autocomplete-popup';
document.body.appendChild(autocompletePopup);

function getSuggestions(prefix) {
  const code = editor.value;
  const matches = [...code.matchAll(/\b(?:int|float|char|void|const)\s+([a-zA-Z_]\w*)/g)];
  const funcs = [...code.matchAll(/\b([a-zA-Z_]\w*)\s*\(/g)];
  let items = new Map();
  matches.forEach(m => items.set(m[1], 'var'));
  funcs.forEach(m => {
      if (!/^(if|while|for|print|input)$/.test(m[1])) items.set(m[1], 'func');
  });
  
  let res = [];
  for (let [k, v] of items.entries()) {
    if (k.startsWith(prefix) && k !== prefix) {
      res.push({ label: k, kind: v });
    }
  }
  return res;
}

let acSelectedIdx = 0;
let acItems = [];
let acPrefixLength = 0;

function showAutocomplete() {
  const s = editor.selectionStart;
  const textBefore = editor.value.substring(0, s);
  const match = textBefore.match(/[a-zA-Z_]\w*$/);
  if (!match) {
    autocompletePopup.style.display = 'none';
    return;
  }
  
  const prefix = match[0];
  acItems = getSuggestions(prefix);
  if (acItems.length === 0) {
    autocompletePopup.style.display = 'none';
    return;
  }
  
  acPrefixLength = prefix.length;
  acSelectedIdx = 0;
  
  // Position popup exactly over cursor roughly
  const lines = textBefore.split('\n');
  const col = lines[lines.length - 1].length;
  const row = lines.length;
  const rect = editor.getBoundingClientRect();
  
  // Approximate cursor position mapping (hack for textarea)
  const lh = 22; // approx line height
  const cw = 8.5; // approx char width
  autocompletePopup.style.left = (rect.left + 50 + col * cw - editor.scrollLeft) + 'px';
  autocompletePopup.style.top = (rect.top + row * lh - editor.scrollTop + 5) + 'px';
  autocompletePopup.style.display = 'flex';
  
  renderAutocomplete();
}

function renderAutocomplete() {
  autocompletePopup.innerHTML = acItems.map((item, i) => 
    `<div class="autocomplete-item ${i === acSelectedIdx ? 'selected' : ''}" data-idx="${i}">
      ${item.label} <span class="kind">${item.kind}</span>
    </div>`
  ).join('');
}

editor.addEventListener('input', () => {
    updateEditor();
    showAutocomplete();
});

editor.addEventListener('scroll', () => {
    highlightEl.scrollTop = editor.scrollTop;
    highlightEl.scrollLeft = editor.scrollLeft;
    lineNums.scrollTop = editor.scrollTop;
});

editor.addEventListener('click', () => {
    updateEditor();
    autocompletePopup.style.display = 'none';
});

editor.addEventListener('keydown', e => {
  if (autocompletePopup.style.display === 'flex') {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      acSelectedIdx = (acSelectedIdx + 1) % acItems.length;
      renderAutocomplete();
      return;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      acSelectedIdx = (acSelectedIdx - 1 + acItems.length) % acItems.length;
      renderAutocomplete();
      return;
    } else if (e.key === 'Enter' || e.key === 'Tab') {
      e.preventDefault();
      const s = editor.selectionStart;
      const item = acItems[acSelectedIdx].label;
      editor.value = editor.value.substring(0, s - acPrefixLength) + item + editor.value.substring(editor.selectionEnd);
      editor.selectionStart = editor.selectionEnd = s - acPrefixLength + item.length;
      autocompletePopup.style.display = 'none';
      updateEditor();
      return;
    } else if (e.key === 'Escape') {
      autocompletePopup.style.display = 'none';
      return;
    }
  }

  // Bracket completion
  const brackets = { '(': ')', '[': ']', '{': '}', '"': '"', "'": "'" };
  if (brackets[e.key]) {
    e.preventDefault();
    const s = editor.selectionStart;
    const c = e.key;
    const pair = brackets[c];
    editor.value = editor.value.substring(0, s) + c + pair + editor.value.substring(editor.selectionEnd);
    editor.selectionStart = editor.selectionEnd = s + 1;
    updateEditor();
    return;
  }
  if ([')', ']', '}', '"', "'"].includes(e.key)) {
    const s = editor.selectionStart;
    if (editor.value[s] === e.key) {
      e.preventDefault();
      editor.selectionStart = editor.selectionEnd = s + 1;
      return;
    }
  }

  if (e.key === 'Tab' && autocompletePopup.style.display !== 'flex') {
    e.preventDefault();
    const s = editor.selectionStart, end = editor.selectionEnd;
    editor.value = editor.value.substring(0, s) + '    ' + editor.value.substring(end);
    editor.selectionStart = editor.selectionEnd = s + 4;
    updateEditor();
  } else if (e.key === 'Enter') {
    e.preventDefault();
    const s = editor.selectionStart;
    const line = editor.value.substring(0, s).split('\n').pop();
    let indent = line.match(/^(\s*)/)[1];
    if (line.trimEnd().endsWith('{')) indent += '    ';
    
    const nextChar = editor.value[s];
    if (line.trimEnd().endsWith('{') && nextChar === '}') {
      const prevIndent = line.match(/^(\s*)/)[1];
      editor.value = editor.value.substring(0, s) + '\n' + indent + '\n' + prevIndent + editor.value.substring(editor.selectionEnd);
      editor.selectionStart = editor.selectionEnd = s + 1 + indent.length;
    } else {
      editor.value = editor.value.substring(0, s) + '\n' + indent + editor.value.substring(editor.selectionEnd);
      editor.selectionStart = editor.selectionEnd = s + 1 + indent.length;
    }
    updateEditor();
  }
});

editor.addEventListener('keyup', e => {
  if (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) {
      updateEditor();
      autocompletePopup.style.display = 'none';
  }
  if (e.key === '}') {
    const s = editor.selectionStart;
    const lines = editor.value.substring(0, s).split('\n');
    const line = lines[lines.length - 1];
    if (/^\s+\}$/.test(line)) {
      const indent = line.match(/^(\s*)/)[1];
      if (indent.length >= 4) {
        editor.value = editor.value.substring(0, s - line.length) + indent.substring(4) + '}' + editor.value.substring(s);
        editor.selectionStart = editor.selectionEnd = s - 4;
        updateEditor();
      }
    }
  }
});

// ── Load Examples ──
async function loadExamples() {
  try {
    const examples = await invoke('list_examples');
    const sel = document.getElementById('example-select');
    sel.innerHTML = '';
    examples.forEach((ex, i) => {
      const opt = document.createElement('option');
      opt.value = i; opt.textContent = ex.name;
      sel.appendChild(opt);
    });
    if (examples.length > 0) {
      editor.value = examples[0].content;
      editor.dataset.original = examples[0].content;
      document.getElementById('file-name').textContent = examples[0].name + '.mini';
      updateEditor();
    }
    window._examples = examples;
  } catch (e) { console.error('Load examples:', e); }
}

document.getElementById('example-select').addEventListener('change', e => {
  const ex = window._examples?.[e.target.value];
  if (ex) {
    editor.value = ex.content; editor.dataset.original = ex.content;
    document.getElementById('file-name').textContent = ex.name + '.mini';
    updateEditor();
  }
});

// ── File Management ──
document.getElementById('btn-open').addEventListener('click', async () => {
    try {
        const res = await invoke('open_file');
        if (res) {
            document.getElementById('file-name').textContent = res[0];
            editor.value = res[1];
            editor.dataset.original = res[1];
            updateEditor();
            document.getElementById('example-select').value = "";
        }
    } catch(e) {
        console.error(e);
        setStatus("打开失败: " + e);
    }
});

document.getElementById('btn-save').addEventListener('click', async () => {
    try {
        const res = await invoke('save_file', { content: editor.value });
        if (res) {
            editor.dataset.original = editor.value;
            updateEditor();
            setStatus("保存成功");
        }
    } catch(e) {
        console.error(e);
        setStatus("保存失败: " + e);
    }
});

// ── Compiler Commands ──
function setOutput(text) { document.getElementById('output-text').textContent = text; }
function setProblems(errors) {
  const el = document.getElementById('problems-list');
  if (!errors || errors.length === 0) {
    el.innerHTML = '<div class="problem-empty">未检测到任何问题。</div>';
    return;
  }
  el.innerHTML = errors.map(e => {
    const cls = /error/i.test(e) ? 'problem-error' : /warn/i.test(e) ? 'problem-warning' : '';
    const icon = /error/i.test(e) ? '✖' : /warn/i.test(e) ? '⚠' : '●';
    return `<div class="problem-item"><span class="problem-icon ${cls}">${icon}</span><span>${e.replace(/</g,'&lt;')}</span></div>`;
  }).join('');
}
function setStatus(text) { document.getElementById('status-text').textContent = text; }

document.getElementById('btn-run').addEventListener('click', async () => {
  setOutput('运行中...\n'); setProblems([]); setStatus('运行中...');
  // Switch to output tab
  document.querySelector('#bottom-tabs .tab[data-tab="output"]').click();
  try {
    const r = await invoke('compile_run', { source: editor.value });
    setOutput(r.stdout + (r.stderr ? '\n' + r.stderr : ''));
    if (!r.success) setProblems(r.stderr.split('\n').filter(l => l.trim()));
    setStatus(r.success ? 'Run completed' : 'Run failed');
  } catch (e) { setOutput('Error: ' + e); setProblems([String(e)]); setStatus('错误'); }
});

document.getElementById('btn-check').addEventListener('click', async () => {
  setStatus('Checking...');
  try {
    const r = await invoke('compile_run', { source: editor.value });
    if (r.success) { setProblems([]); setStatus('无错误'); }
    else { setProblems(r.stderr.split('\n').filter(l => l.trim())); setStatus('发现错误'); }
    document.querySelector('#bottom-tabs .tab[data-tab="problems"]').click();
  } catch (e) { setProblems([String(e)]); setStatus('Error'); }
});

// ── Analysis Commands ──
function parseTokens(output) {
  return output.split('\n').filter(l => !l.startsWith('===')).map(l => {
    const m = l.match(/\[(\d+):(\d+)\]\s+(.*)/);
    return m ? { line: m[1], col: m[2], value: m[3] } : null;
  }).filter(Boolean);
}

function showTokens(output) {
  const tokens = parseTokens(output);
  const tbody = document.querySelector('#token-table tbody');
  tbody.innerHTML = tokens.map(t => {
    const cls = /\b(int|float|void|if|else|while|for|return)\b/.test(t.value) ? 'syn-kw' : '';
    return `<tr><td>${t.line}</td><td>${t.col}</td><td class="${cls}">${t.value.replace(/</g,'&lt;')}</td></tr>`;
  }).join('');
  document.querySelector('#viz-tabs .tab[data-tab="tokens"]').click();
}

function showIR(output) {
  const lines = output.split('\n').filter(l => !l.startsWith('==='));
  document.getElementById('ir-output').textContent = lines.join('\n');
  document.querySelector('#viz-tabs .tab[data-tab="ir"]').click();
}

function showQuads(output) {
  const tbody = document.querySelector('#quad-table tbody');
  const rows = output.split('\n').filter(l => !l.startsWith('===')).map(l => {
    const m = l.match(/\s*(\d+):\s*\((\w+),\s*([^,]*),\s*([^,]*),\s*([^)]*)\)/);
    return m ? `<tr><td>${m[1]}</td><td class="syn-kw">${m[2]}</td><td>${m[3].trim()}</td><td>${m[4].trim()}</td><td>${m[5].trim()}</td></tr>` : '';
  }).join('');
  tbody.innerHTML = rows;
  document.querySelector('#viz-tabs .tab[data-tab="quads"]').click();
}

let cfgScale = 1.0;

function showCFG(output) {
  const container = document.getElementById('cfg-container');
  if (output.includes('<svg')) {
    container.innerHTML = output.substring(output.indexOf('<svg'));
    // Make SVG responsive and readable
    const svg = container.querySelector('svg');
    if (svg) {
      cfgScale = 1.0;
      svg.style.transition = 'width 0.2s, height 0.2s';
      svg.dataset.origWidth = svg.getAttribute('width') || '100%';
      svg.dataset.origHeight = svg.getAttribute('height') || '100%';
      svg.style.width = svg.dataset.origWidth;
      svg.style.height = svg.dataset.origHeight;
      // Invert colors for dark mode
      svg.style.filter = 'invert(1) hue-rotate(180deg)';
    }
  } else {
    container.innerHTML = `<pre style="padding:16px;font-family:var(--font-mono);font-size:11px;color:var(--on-surface);white-space:pre-wrap;">${output.replace(/</g,'&lt;')}</pre>`;
  }
  document.querySelector('#viz-tabs .tab[data-tab="cfg"]').click();
}

function updateCfgZoom() {
  const svg = document.querySelector('#cfg-container svg');
  if (svg && svg.dataset.origWidth) {
    const w = parseFloat(svg.dataset.origWidth);
    const h = parseFloat(svg.dataset.origHeight);
    const unitW = svg.dataset.origWidth.replace(/[0-9.]/g, '');
    const unitH = svg.dataset.origHeight.replace(/[0-9.]/g, '');
    svg.style.width = (w * cfgScale) + unitW;
    svg.style.height = (h * cfgScale) + unitH;
  }
}

let dagScale = 1.0;

function showDAG(output) {
  const container = document.getElementById('dag-container');
  if (output.includes('<svg')) {
    container.innerHTML = output.substring(output.indexOf('<svg'));
    const svg = container.querySelector('svg');
    if (svg) {
      dagScale = 1.0;
      svg.style.transition = 'width 0.2s, height 0.2s';
      svg.dataset.origWidth = svg.getAttribute('width') || '100%';
      svg.dataset.origHeight = svg.getAttribute('height') || '100%';
      updateDagZoom();
    }
  } else {
    container.innerHTML = `<pre>${output}</pre>`;
  }
}

function updateDagZoom() {
  const svg = document.querySelector('#dag-container svg');
  if (svg && svg.dataset.origWidth) {
    const w = parseFloat(svg.dataset.origWidth);
    const h = parseFloat(svg.dataset.origHeight);
    const unitW = svg.dataset.origWidth.replace(/[0-9.]/g, '');
    const unitH = svg.dataset.origHeight.replace(/[0-9.]/g, '');
    svg.style.width = (w * dagScale) + unitW;
    svg.style.height = (h * dagScale) + unitH;
  }
}

let cfgPostScale = 1.0;

function showCFGPost(output) {
  const container = document.getElementById('cfg-post-container');
  if (output.includes('<svg')) {
    container.innerHTML = output.substring(output.indexOf('<svg'));
    const svg = container.querySelector('svg');
    if (svg) {
      cfgPostScale = 1.0;
      svg.style.transition = 'width 0.2s, height 0.2s';
      svg.dataset.origWidth = svg.getAttribute('width') || '100%';
      svg.dataset.origHeight = svg.getAttribute('height') || '100%';
      updateCfgPostZoom();
    }
  } else {
    container.innerHTML = `<pre>${output}</pre>`;
  }
}

function updateCfgPostZoom() {
  const svg = document.querySelector('#cfg-post-container svg');
  if (svg && svg.dataset.origWidth) {
    const w = parseFloat(svg.dataset.origWidth);
    const h = parseFloat(svg.dataset.origHeight);
    const unitW = svg.dataset.origWidth.replace(/[0-9.]/g, '');
    const unitH = svg.dataset.origHeight.replace(/[0-9.]/g, '');
    svg.style.width = (w * cfgPostScale) + unitW;
    svg.style.height = (h * cfgPostScale) + unitH;
  }
}

function showBonus(output) {
  document.getElementById('bonus-output').textContent = output;
}

document.getElementById('cfg-zoom-in')?.addEventListener('click', () => { cfgScale *= 1.2; updateCfgZoom(); });
document.getElementById('cfg-zoom-out')?.addEventListener('click', () => { cfgScale /= 1.2; updateCfgZoom(); });
document.getElementById('cfg-fit')?.addEventListener('click', () => { cfgScale = 1.0; updateCfgZoom(); });

document.getElementById('dag-zoom-in')?.addEventListener('click', () => { dagScale *= 1.2; updateDagZoom(); });
document.getElementById('dag-zoom-out')?.addEventListener('click', () => { dagScale /= 1.2; updateDagZoom(); });
document.getElementById('dag-fit')?.addEventListener('click', () => { dagScale = 1.0; updateDagZoom(); });

document.getElementById('cfg-post-zoom-in')?.addEventListener('click', () => { cfgPostScale *= 1.2; updateCfgPostZoom(); });
document.getElementById('cfg-post-zoom-out')?.addEventListener('click', () => { cfgPostScale /= 1.2; updateCfgPostZoom(); });
document.getElementById('cfg-post-fit')?.addEventListener('click', () => { cfgPostScale = 1.0; updateCfgPostZoom(); });

function showTrace(output) {
  traceSteps = [];
  let current = null;
  output.split('\n').forEach(line => {
    line = line.trim();
    if (line.startsWith('===')) return;
    const m = line.match(/PC:\s*(\d+)\s*\|\s*(.*)/);
    if (m) { if (current) traceSteps.push(current); current = { pc: m[1], instr: m[2].trim(), output: '', vars: {} }; return; }
    const m2 = line.match(/Output:\s*(.*)/);
    if (m2 && current) { current.output = m2[1].trim(); return; }
    const m3 = line.match(/Vars:\s*\{(.*)\}/);
    if (m3 && current) {
      m3[1].replace(/"(\w+)":\s*\w+\(([^)]*)\)/g, (_, k, v) => { current.vars[k] = v; });
    }
  });
  if (current) traceSteps.push(current);
  const tbody = document.querySelector('#trace-table tbody');
  tbody.innerHTML = traceSteps.map((s, i) => {
    const vars = Object.entries(s.vars).map(([k,v]) => `${k}=${v}`).join(', ');
    return `<tr data-idx="${i}"><td>${s.pc}</td><td>${s.instr}</td><td>${s.output}</td><td>${vars}</td></tr>`;
  }).join('');
  tbody.querySelectorAll('tr').forEach(tr => {
    tr.addEventListener('click', () => gotoTrace(parseInt(tr.dataset.idx)));
  });
  traceIdx = 0;
  updateTraceUI();
  document.querySelector('#viz-tabs .tab[data-tab="trace"]').click();
}

function showAST(output) {
  try {
    const data = JSON.parse(output);
    const tree = document.getElementById('ast-tree');
    tree.innerHTML = '';
    tree.appendChild(buildTreeNode('IR Program', data));
    document.querySelector('#viz-tabs .tab[data-tab="ast"]').click();
  } catch (e) { console.error('AST parse error:', e); }
}

function buildTreeNode(label, obj) {
  const div = document.createElement('div');
  div.className = 'tree-node';
  if (typeof obj === 'object' && obj !== null) {
    const toggle = document.createElement('span');
    toggle.className = 'tree-toggle'; toggle.textContent = '▼';
    const lbl = document.createElement('span');
    lbl.className = 'tree-node-label';
    lbl.innerHTML = `<span class="tree-key">${label}</span>`;
    const children = document.createElement('div');
    children.className = 'tree-children';
    if (Array.isArray(obj)) {
      lbl.innerHTML += `<span class="tree-value">[${obj.length}]</span>`;
      obj.forEach((item, i) => children.appendChild(buildTreeNode(`[${i}]`, item)));
    } else {
      Object.entries(obj).forEach(([k, v]) => children.appendChild(buildTreeNode(k, v)));
    }
    toggle.addEventListener('click', () => {
      const vis = children.style.display !== 'none';
      children.style.display = vis ? 'none' : 'block';
      toggle.textContent = vis ? '▶' : '▼';
    });
    div.appendChild(toggle); div.appendChild(lbl); div.appendChild(children);
  } else {
    const lbl = document.createElement('span');
    lbl.className = 'tree-node-label';
    lbl.innerHTML = `<span class="tree-key">${label}</span><span class="tree-value">${String(obj)}</span>`;
    div.appendChild(document.createTextNode('  ')); div.appendChild(lbl);
  }
  return div;
}

function gotoTrace(idx) {
  if (traceSteps.length === 0) return;
  traceIdx = Math.max(0, Math.min(idx, traceSteps.length - 1));
  updateTraceUI();
}

function updateTraceUI() {
  document.getElementById('trace-label').textContent = traceSteps.length ? `${traceIdx + 1} / ${traceSteps.length}` : '0 / 0';
  document.querySelectorAll('#trace-table tbody tr').forEach((tr, i) => {
    tr.classList.toggle('selected', i === traceIdx);
  });
  if (traceSteps[traceIdx]) {
    const vars = traceSteps[traceIdx].vars;
    const el = document.getElementById('trace-vars');
    el.textContent = Object.keys(vars).length ? Object.entries(vars).map(([k,v]) => `${k} = ${v}`).join('\n') : '(no variables)';
  }
}

document.getElementById('trace-first').addEventListener('click', () => gotoTrace(0));
document.getElementById('trace-prev').addEventListener('click', () => gotoTrace(traceIdx - 1));
document.getElementById('trace-next').addEventListener('click', () => gotoTrace(traceIdx + 1));
document.getElementById('trace-last').addEventListener('click', () => gotoTrace(traceSteps.length - 1));

async function runAnalysis(cmd) {
  setStatus(`正在分析 (${cmd})...`);
  try {
    const fn = { tokens: 'compile_tokens', ir: 'compile_ir', quads: 'compile_quads', cfg: 'compile_cfg', trace: 'compile_trace', json: 'compile_json' }[cmd];
    const r = await invoke(fn, { source: editor.value });
    if (!r.success) { setProblems(r.stderr.split('\n').filter(l => l.trim())); setStatus('错误'); return; }
    ({ tokens: showTokens, ir: showIR, quads: showQuads, cfg: showCFG, trace: showTrace, json: showAST })[cmd](r.stdout);
    setStatus(`${cmd} complete`);
  } catch (e) { setProblems([String(e)]); setStatus('错误'); }
}

document.getElementById('btn-tokens').addEventListener('click', () => runAnalysis('tokens'));
document.getElementById('btn-ir').addEventListener('click', () => runAnalysis('ir'));
document.getElementById('btn-quads').addEventListener('click', () => runAnalysis('quads'));
document.getElementById('btn-cfg').addEventListener('click', () => runAnalysis('cfg'));
document.getElementById('btn-trace').addEventListener('click', () => runAnalysis('trace'));

document.getElementById('btn-analyze-all').addEventListener('click', async () => {
  setStatus('一键分析中...');
  try {
    const r = await invoke('analyze_all', { source: editor.value });
    if (r.tokens) showTokens(r.tokens);
    if (r.ir) showIR(r.ir);
    if (r.quads) showQuads(r.quads);
    if (r.cfg) showCFG(r.cfg);
    if (r.dag) showDAG(r.dag);
    if (r.cfg_post) showCFGPost(r.cfg_post);
    if (r.bonus) showBonus(r.bonus);
    if (r.trace) showTrace(r.trace);
    if (r.json) showAST(r.json);
    if (r.errors.length) setProblems(r.errors);
    setStatus('分析完成');
  } catch (e) { setProblems([String(e)]); setStatus('错误'); }
});

// ── Log Scanner ──
const LOG_EXAMPLE = `2026-05-06 10:12:33 INFO  user=admin status=200 ip=192.168.1.10
2026-05-06 10:12:34 ERROR user=root status=500 ip=10.0.0.1
2026-05-06 10:12:35 WARN  user=guest status=403 ip=172.16.0.5
2026-05-06 10:13:01 DEBUG user=admin status=200 ip=192.168.1.10
2026-05-06 10:13:02 INFO  user=test status=404 ip=10.0.0.2`;

async function initLogScanner() {
  try {
    const r = await invoke('build_automata', { patterns: null });
    // Patterns table
    const ptb = document.querySelector('#pattern-table tbody');
    ptb.innerHTML = r.patterns.map(p => `<tr><td class="kw-${p.keyword.toLowerCase()}">${p.keyword}</td><td><code>${p.regex.replace(/</g,'&lt;')}</code></td><td>${p.example}</td></tr>`).join('');
    // Stats
    document.getElementById('automata-stats').textContent = `NFA: ${r.nfa_state_count} states | DFA: ${r.dfa_state_count} states | Minimized: ${r.min_dfa_state_count} states`;
    // NFA table
    const ntb = document.querySelector('#nfa-table tbody');
    ntb.innerHTML = r.nfa_transitions.slice(0, 200).map(t => `<tr><td>${t.from}</td><td>${t.input === 'ε' ? 'ε (epsilon)' : t.input}</td><td>${t.to}</td><td>${t.state_type}</td></tr>`).join('');
    // DFA tables
    renderDfaTable('dfa-original-container', r.dfa_table);
    renderDfaTable('dfa-minimized-container', r.min_dfa_table);
  } catch (e) { console.error('Init log scanner:', e); }
}

function renderDfaTable(containerId, rows) {
  if (!rows || rows.length === 0) return;
  const allSyms = new Set();
  rows.forEach(r => Object.keys(r.transitions).forEach(k => allSyms.add(k)));
  const syms = [...allSyms].sort();
  const container = document.getElementById(containerId);
  let html = '<table class="data-table"><thead><tr><th>State</th>';
  syms.forEach(s => html += `<th>${s}</th>`);
  html += '<th>Accept</th></tr></thead><tbody>';
  rows.forEach(r => {
    html += `<tr><td>${r.state}</td>`;
    syms.forEach(s => html += `<td>${r.transitions[s] !== undefined ? r.transitions[s] : ''}</td>`);
    html += `<td>${r.accept || ''}</td></tr>`;
  });
  html += '</tbody></table>';
  container.innerHTML = html;
}

document.getElementById('btn-rebuild').addEventListener('click', initLogScanner);
document.getElementById('btn-load-log-example').addEventListener('click', () => { document.getElementById('log-input').value = LOG_EXAMPLE; });

document.getElementById('btn-scan').addEventListener('click', async () => {
  const text = document.getElementById('log-input').value;
  if (!text.trim()) return;
  try {
    const r = await invoke('scan_log', { text, patterns: null });
    const tbody = document.querySelector('#scan-result-table tbody');
    tbody.innerHTML = r.matches.map(m => `<tr><td>${m.line}</td><td class="kw-${m.keyword.toLowerCase()}">${m.keyword}</td><td>${m.text}</td><td>${m.start}</td><td>${m.end}</td></tr>`).join('');
    document.getElementById('scan-info').textContent = `Found ${r.total} matches`;
  } catch (e) { console.error('Scan error:', e); }
});

// ── IR Converter ──
async function initIrConverter() {
  try {
    const examples = await invoke('list_ir_examples');
    const sel = document.getElementById('ir-example-select');
    sel.innerHTML = '';
    examples.forEach((ex, i) => {
      const opt = document.createElement('option');
      opt.value = i; opt.textContent = ex.name;
      sel.appendChild(opt);
    });
    window._irExamples = examples;
    // Render docs
    document.getElementById('ir-docs-content').innerHTML = `
<h2>Quadruple → LLVM IR Conversion Rules</h2>
<h3>1. Variables</h3>
<p><strong>Regular</strong> (a, b, c): <code>%var = alloca i32</code></p>
<p><strong>Temporary</strong> (t1, t2): SSA values, no alloca</p>
<p><strong>Constants</strong> (10, 20): Used directly</p>
<h3>2. Assignment: (=, value, _, target)</h3>
<pre>store i32 10, ptr %a       ; constant
%v1 = load i32, ptr %a     ; variable → load + store
store i32 %v1, ptr %b</pre>
<h3>3. Arithmetic: (+, a, b, t1)</h3>
<pre>%v1 = load i32, ptr %a
%v2 = load i32, ptr %b
%t1 = add i32 %v1, %v2
; ops: add, sub, mul, sdiv</pre>
<h3>4. Conditional Jump: (J>, a, b, target)</h3>
<pre>%cmp1 = icmp sgt i32 %v1, %v2
br i1 %cmp1, label %Ltarget, label %Lnext
; predicates: sgt, slt, sge, sle, eq, ne</pre>
<h3>5. Unconditional Jump: (J, _, _, target)</h3>
<pre>br label %Ltarget</pre>
<h3>6. Return: (return, value, _, _)</h3>
<pre>%v = load i32, ptr %value
ret i32 %v</pre>
<h3>7. Key Concepts</h3>
<table><tr><td>alloca</td><td>Stack allocation</td></tr>
<tr><td>store</td><td>Write to memory</td></tr>
<tr><td>load</td><td>Read from memory</td></tr>
<tr><td>icmp</td><td>Integer comparison</td></tr>
<tr><td>br</td><td>Branch / jump</td></tr>
<tr><td>ret</td><td>Return</td></tr></table>`;
  } catch (e) { console.error('Init IR converter:', e); }
}

document.getElementById('btn-load-ir').addEventListener('click', () => {
  const ex = window._irExamples?.[document.getElementById('ir-example-select').value];
  if (ex) document.getElementById('quad-input').value = ex.content;
});

document.getElementById('btn-convert').addEventListener('click', async () => {
  const text = document.getElementById('quad-input').value;
  if (!text.trim()) return;
  try {
    const r = await invoke('convert_quads_to_ir', { text });
    document.getElementById('llvm-ir-output').textContent = r.ir;
    document.getElementById('steps-output').textContent = r.steps.map(s => `${'='.repeat(50)}\n[${s.title}]\n${s.detail}\n`).join('\n');
    // Quad table
    const tbody = document.querySelector('#ir-quad-table tbody');
    tbody.innerHTML = r.quads.map(q => `<tr><td>${q.index}</td><td class="syn-kw">${q.op}</td><td>${q.arg1}</td><td>${q.arg2}</td><td>${q.result}</td></tr>`).join('');
  } catch (e) {
    document.getElementById('llvm-ir-output').textContent = 'Error: ' + e;
  }
});

document.getElementById('btn-clear-ir').addEventListener('click', () => { document.getElementById('quad-input').value = ''; });

// ── Resizer ──
function initResizer(resizer, direction) {
  let startPos, startSize1, startSize2, el1, el2;
  resizer.addEventListener('mousedown', e => {
    e.preventDefault();
    resizer.classList.add('active');
    el1 = resizer.previousElementSibling;
    el2 = resizer.nextElementSibling;
    if (!el1 || !el2) return;
    if (direction === 'h') {
      startPos = e.clientX;
      startSize1 = el1.offsetWidth;
      startSize2 = el2.offsetWidth;
    } else {
      startPos = e.clientY;
      startSize1 = el1.offsetHeight;
      startSize2 = el2.offsetHeight;
    }
    document.addEventListener('mousemove', onMove);
    document.addEventListener('mouseup', onUp);
  });
  function onMove(e) {
    const diff = direction === 'h' ? e.clientX - startPos : e.clientY - startPos;
    const newSize1 = Math.max(100, startSize1 + diff);
    const newSize2 = Math.max(100, startSize2 - diff);
    if (direction === 'h') {
      el1.style.width = newSize1 + 'px'; el1.style.flex = 'none';
      el2.style.width = newSize2 + 'px'; el2.style.flex = 'none';
    } else {
      el1.style.height = newSize1 + 'px'; el1.style.flex = 'none';
      el2.style.height = newSize2 + 'px'; el2.style.flex = 'none';
    }
  }
  function onUp() {
    resizer.classList.remove('active');
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
  }
}

document.querySelectorAll('.resizer-h').forEach(r => initResizer(r, 'h'));
document.querySelectorAll('.resizer-v').forEach(r => initResizer(r, 'v'));

// ── Init ──
window.addEventListener('DOMContentLoaded', () => {
  loadExamples();
  initLogScanner();
  initIrConverter();
});
