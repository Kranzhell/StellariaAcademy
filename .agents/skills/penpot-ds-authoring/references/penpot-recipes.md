# Recetas Penpot MCP (verificadas)

Snippets para pegar dentro de `tools.penpot.execute_code({ code })`, en una sola cadena JS.
Los `\\{`/`\\}` de los regex van con doble barra porque la cadena viaja serializada.

## 1. Helpers base

```js
function fillOf(c) {
  if (typeof c === 'string' && /^#[0-9A-Fa-f]{8}$/.test(c))
    return { fillColor: c.slice(0,7), fillOpacity: parseInt(c.slice(7),16)/255 };
  return { fillColor: c, fillOpacity: 1 };
}
function stroke(s, c) {
  try { s.strokes = [{ strokeColor: c, strokeWidth: 1 }]; } catch (e) {}
}
function B(parent, name, o) {
  o = o || {};
  const b = penpot.createBoard(); b.name = name;
  if (parent) parent.appendChild(b);
  b.addFlexLayout();
  const f = b.flex;
  f.dir = o.dir || 'column';
  f.rowGap = o.rowGap == null ? 10 : o.rowGap;
  f.columnGap = o.colGap == null ? 10 : o.colGap;
  const p = o.pad == null ? 12 : o.pad;
  f.topPadding = p; f.rightPadding = p; f.bottomPadding = p; f.leftPadding = p;
  if (o.padX != null) { f.leftPadding = o.padX; f.rightPadding = o.padX; }
  if (o.padY != null) { f.topPadding = o.padY; f.bottomPadding = o.padY; }
  f.alignItems = o.align || 'stretch';
  f.verticalSizing = 'auto';
  f.horizontalSizing = parent ? 'fill' : 'fix';
  if (parent) {
    b.layoutChild.horizontalSizing = o.childFill === false ? 'auto' : 'fill';
    b.layoutChild.verticalSizing = 'auto';
  }
  b.fills = o.fill ? [fillOf(o.fill)] : [];
  return b;
}
function T(parent, str, o) {
  o = o || {};
  const t = penpot.createText(String(str));
  t.name = o.name || String(str).slice(0, 26);
  parent.appendChild(t);
  t.fontSize = o.size || 12;
  t.fills = [fillOf(o.color || '#181B1F')];
  if (o.weight) t.fontWeight = String(o.weight);   // nunca 500
  if (o.w) {
    t.resize(o.w, 10);
    t.growType = o.grow || 'auto-height';
    t.layoutChild.horizontalSizing = 'fix';
  } else {
    t.growType = 'auto-width';
    t.layoutChild.horizontalSizing = 'auto';
  }
  t.layoutChild.verticalSizing = 'auto';
  return t;
}
function divider(parent, name) {
  const b = penpot.createBoard(); b.name = name; parent.appendChild(b);
  b.resize(100, 2); b.fills = [{ fillColor: '#2A5FB7', fillOpacity: 1 }];
  b.layoutChild.horizontalSizing = 'fill';
  b.layoutChild.verticalSizing = 'fix';
  return b;
}
```

## 2. OKLCH → Hex y Hex → OKLCH

```js
function oklchToHex(L, C, H, a) {
  const r = Math.PI/180, x = C*Math.cos(H*r), y = C*Math.sin(H*r);
  const l_ = L/100 + 0.3963377774*x + 0.2158037573*y;
  const m_ = L/100 - 0.1055613458*x - 0.0638541728*y;
  const s_ = L/100 - 0.0894841775*x - 1.2914855480*y;
  const l=l_**3, m=m_**3, s=s_**3;
  const v = [
     4.0767416621*l - 3.3077115913*m + 0.2309699292*s,
    -1.2684380046*l + 2.6097574011*m - 0.3413193965*s,
    -0.0041960863*l - 0.7034186147*m + 1.7076147010*s
  ];
  let hex = '#' + v.map(q => {
    const t = Math.min(1, Math.max(0, q));
    return Math.round((t <= 0.0031308 ? t*12.92 : 1.055*t**(1/2.4)-0.055)*255)
      .toString(16).padStart(2,'0');
  }).join('').toUpperCase();
  if (a !== undefined) hex += Math.round(a*255).toString(16).padStart(2,'0').toUpperCase();
  return hex;
}
function hexToOklch(hex) {
  const h = hex.replace('#','');
  const rgb = [0,2,4].map(i => parseInt(h.slice(i,i+2),16)/255);
  const lin = rgb.map(c => c <= 0.04045 ? c/12.92 : ((c+0.055)/1.055)**2.4);
  const [r,g,b] = lin;
  const l=(0.4122214708*r+0.5363325363*g+0.0514459929*b)**(1/3);
  const m=(0.2119034982*r+0.6806995451*g+0.1073969566*b)**(1/3);
  const s=(0.0883024619*r+0.2817188376*g+0.6299787005*b)**(1/3);
  const L=0.2104542553*l+0.7936177850*m-0.0040720468*s;
  const A=1.9779984951*l-2.4285922050*m+0.4505937099*s;
  const B=0.0259040371*l+0.7827717662*m-0.8086757660*s;
  const C=Math.sqrt(A*A+B*B);
  let H=Math.atan2(B,A)*180/Math.PI; if (H<0) H+=360;
  return `oklch(${(L*100).toFixed(1)}% ${C.toFixed(3)} ${H.toFixed(0)})`;
}
```

## 3. Escritura segura de tokens

```js
const cat = penpot.library.local.tokens;
function ensureSet(name, active) {
  let s = cat.sets.find(x => x.name === name);
  if (!s) s = cat.addSet({ name, active });
  else if (s.active !== active) s.toggleActive();
  return s;
}
function rebuild(set, list) {           // list: [{name, value, description}]
  [...set.tokens].forEach(t => t.remove());
  list.forEach(o => {
    const t = set.addToken({ type: 'color', name: o.name, value: o.value });
    t.description = o.description;      // anotación OKLCH
  });
}
// Referencia L1: value = '{primitive.slate.canvas}'
// themes: light.addSet(Semantic); dark.addSet(Semantic Dark);
//         light.addSet(Academic);  dark.addSet(Academic Dark);
```

Verificación de cero Hex sueltos:

```js
const bad = ['Semantic','Semantic Dark','Academic','Academic Dark']
  .flatMap(n => penpot.library.local.tokens.sets.find(s=>s.name===n).tokens
    .filter(t => !/^\{primitive\./.test(t.value))
    .map(t => n + ':' + t.name + '=' + t.value));
// Exigir bad.length === 0
```

## 4. Grilla de swatches (6 por fila)

```js
const G = B(section, 'swatch grid', { dir:'row', rowGap:12, colGap:12, pad:0 });
G.flex.wrap = 'wrap';
function card(G, t) {
  const c = B(G, 'sw ' + t.name, { pad:10, rowGap:3, fill:'#FFFFFF', width:212, childFill:false });
  stroke(c, '#DFE1E5');
  const sw = penpot.createBoard(); sw.name = 'muestra'; c.appendChild(sw);
  sw.resize(190, 34); sw.fills = [fillOf(t.resolvedValueString)]; sw.borderRadius = 6;
  sw.layoutChild.horizontalSizing = 'fix';
  sw.layoutChild.verticalSizing = 'fix';
  T(c, t.name.replace('primitive.',''), { name:'name '+t.name, size:9, weight:700, w:190 });
  T(c, t.resolvedValueString, { name:'hex '+t.name, size:9, color:'#51555C', w:190 });
  T(c, t.description || '', { name:'oklch '+t.name, size:8, color:'#6D727A', w:190 });
  return c;
}
```

## 5. Badge tinted con borde real

```js
const b = B(row, 'pill ' + key, {
  dir:'row', pad:0, padX:10, padY:4, align:'center',
  childFill:false, fill: raw(set, key + '.bg')
});
b.borderRadius = 14;
stroke(b, raw(set, key + '.border'));
T(b, label, { size:10, weight:700, color: raw(set, key + '.fg') });
```

## 6. Corrector de altura + auditoría (cerrar siempre con 0/0)

```js
function fix(n) {
  (n.children || []).forEach(fix);
  if (n.flex && n.children.length) {
    const need = Math.max(...n.children.map(k => k.y + k.height))
               - n.y + (n.flex.bottomPadding || 0) + 2;
    if (n.height < need - 1) {
      n.flex.verticalSizing = 'fix';
      n.resize(n.width || 100, need);
    }
  }
}
penpot.currentPage.root.children.forEach(fix);

function box(n){ return {x:n.x,y:n.y,width:n.width||0,height:n.height||0}; }
let overlaps = 0, collapsed = 0;
function walk(n) {
  if (n.flex && n.children.length && n.height < 3) collapsed++;
  const kids = n.children || [];
  for (let i=0;i<kids.length;i++) for (let j=i+1;j<kids.length;j++) {
    const A=box(kids[i]), Bx=box(kids[j]);
    const ox=Math.min(A.x+A.width,Bx.x+Bx.width)-Math.max(A.x,Bx.x);
    const oy=Math.min(A.y+A.height,Bx.y+Bx.height)-Math.max(A.y,Bx.y);
    if (ox>2 && oy>2) overlaps++;
  }
  kids.forEach(walk);
}
penpot.currentPage.root.children.forEach(walk);
return { overlaps, collapsed };
```

## 7. Export y reintentos

```js
// Obtener ids
const ids = await tools.penpot.execute_code({
  code: "return penpot.currentPage.root.children[0].children.map(c=>({id:c.id,name:c.name}));"
});
// Exportar cada sección y la vista general
await tools.penpot.export_shape({ shapeId: ids.result[0].id, format: 'png' });

async function call(code, attempts = 4) {
  let last;
  for (let i=0;i<attempts;i++) {
    try { return await tools.penpot.execute_code({ code }); }
    catch (e) { last = e; }
  }
  throw last;
}
```

## 8. Ratios WCAG (para reportar)

```js
function lum(hex) {
  const h = hex.replace('#','');
  const rgb = [0,2,4].map(i => parseInt(h.slice(i,i+2),16)/255);
  const lin = rgb.map(c => c <= 0.04045 ? c/12.92 : ((c+0.055)/1.055)**2.4);
  return 0.2126*lin[0] + 0.7152*lin[1] + 0.0722*lin[2];
}
function ratio(a, b) {
  const la=lum(a), lb=lum(b);
  return ((Math.max(la,lb)+0.05)/(Math.min(la,lb)+0.05)).toFixed(2);
}
```
