import ts from 'typescript';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fullSourceRoot } from './sources.mjs';
import { containerMembers } from './container-members.mjs';

function parse(name) {
  const text = readFileSync(resolve(fullSourceRoot, name), 'utf8');
  return ts.createSourceFile(name, text, ts.ScriptTarget.Latest, true);
}

function nameOf(node, file) {
  if (ts.isConstructorDeclaration(node)) return 'constructor';
  if (node.name) return node.name.getText(file);
  if (ts.isVariableStatement(node)) return node.declarationList.declarations[0].name.getText(file);
  return '';
}

function apply(file, edits) {
  let output = file.text;
  let previous = output.length;
  for (const { node, text = '' } of edits.sort((a, b) => b.node.getFullStart() - a.node.getFullStart())) {
    if (node.getEnd() > previous) throw new Error(`Overlapping profile source adaptations in ${file.fileName}`);
    output = output.slice(0, node.getFullStart()) + text + output.slice(node.getEnd());
    previous = node.getFullStart();
  }
  return output;
}

function required(nodes, names, file) {
  return names.map((name) => {
    const found = nodes.filter((node) => nameOf(node, file) === name);
    if (found.length !== 1) throw new Error(`MasonKit projection requires exactly one ${file.fileName}:${name}; found ${found.length}`);
    return found[0];
  });
}

/** Project the shared view without text, HTML, and widget code for a layout profile. */
export function layoutCommonSource({ images = false, inputs = false, mobile = false, desktop = false } = {}) {
  const file = parse('common.ts');
  const [view] = required(file.statements, ['ViewBase'], file);
  const edits = [];
  const removeTop = required(file.statements, [
    'textContentProperty', 'windowsRunCounts', 'hasPseudoClasses', 'setPseudoClass', 'windowsNativeOf', 'windowsBreakRun',
    'windowsMemberKind', 'windowsInnerHTML', 'setWindowsInnerHTML',
    ...(!(desktop && inputs) ? ['windowsFontSource'] : []),
    'TextBase', 'ButtonBase',
    ...(inputs ? [] : ['InputEvent', 'CompositionEvent', 'KeyboardEvent']),
    ...(images ? [] : ['srcProperty', 'ImageBase']),
  ], file);
  edits.push(...removeTop.map((node) => ({ node })));
  for (const node of file.statements) {
    if (ts.isImportDeclaration(node) && ['./text-node', './text-runs', './framework-registry'].includes(node.moduleSpecifier.text)) edits.push({ node });
    if (ts.isExpressionStatement(node)) {
      const registration = /^(textProperty|textContentProperty|srcProperty)\.register\(/.exec(node.getText(file));
      if (registration && !(images && registration[1] === 'srcProperty')) edits.push({ node });
    }
  }
  const [owner, getStyle, wrap] = required(file.statements, ['nativeOwnerFor', 'getViewStyle', 'wrapNativeEvent'], file);
  edits.push({ node: owner, text: `\nfunction nativeOwnerFor(nativeView: any): ViewBase | NSViewBase | null {\n  return getWeakRefValue<ViewBase | NSViewBase>(nativeView?.__masonOwner);\n}\n` });
  edits.push({ node: getStyle, text: '\n' + getStyle.getText(file).replace('WeakRef<NSViewBase> | WeakRef<TextBase>', 'WeakRef<NSViewBase>') });
  if (!inputs) edits.push({ node: wrap, text: '\nfunction wrapNativeEvent(type: string): Event {\n  return POINTER_EVENTS.has(type) ? new PointerEvent() : new Event();\n}\n' });
  if (inputs) {
    const [inputEvent] = required(file.statements, ['InputEvent'], file);
    const branches = inputEvent.members.flatMap((member) => member.body?.statements ?? []);
    for (const branch of branches) {
      if (ts.isIfStatement(branch) && !['__ANDROID__', ...(mobile ? ['__APPLE__'] : []),
        ...(desktop ? ['__WINDOWS__ || __LINUX__'] : [])].includes(branch.expression.getText(file))) edits.push({ node: branch });
    }
  }

  const replace = required(view.members, [
    '_children', 'addChild', 'insertBefore', 'insertChild', 'replaceChild', 'removeChild', 'removeChildren', '_nativeIndexFor',
  ], file);
  edits.push(...replace.map((node, index) => ({ node, text: index === 0 ? '\n' + containerMembers : '' })));
  // Contiguous native text/run reconciliation block, including its Windows path.
  const [first, last] = required(view.members, ['_createOrUpdateNativeTextNode', '[textProperty.setNative]'], file);
  const textMembers = view.members.filter((node) => node.getStart(file) >= first.getStart(file) && node.getEnd() <= last.getEnd());
  if (textMembers.length !== 34) throw new Error(`ViewBase text boundary changed (${textMembers.length} members); review the projection.`);
  edits.push(...textMembers.map((node) => ({ node })));
  edits.push(...required(view.members, ['[textContentProperty.setNative]'], file).map((node) => ({ node })));
  const fullMutations = required(view.members, [
    '_edgeChildren', '_syncEdgeChildren', '_masonAddChild', '_masonInsertChild', '_masonReplaceChild', '_masonRemoveChild', '_masonRemoveChildren',
  ], file);
  edits.push(...fullMutations.map((node) => ({ node })));
  for (const name of ['innerHTML', '_windowsNativeIndexOf', '_nativeRemoveChildNode', '_windowsAttachPlaceholder', '_windowsDetachPlaceholder']) {
    const found = view.members.filter((node) => nameOf(node, file) === name);
    if (found.length !== (name === 'innerHTML' ? 2 : 1)) throw new Error(`ViewBase boundary changed: ${name}`);
    if (!(desktop && name === '_windowsNativeIndexOf')) edits.push(...found.map((node) => ({ node })));
  }
  if (desktop) {
    const [attach, detach] = required(view.members, ['_windowsAttach', '_windowsDetachChild'], file);
    edits.find(({ node }) => node === attach).text = '\n  _windowsAttach(_child: any): boolean { return false; }\n';
    edits.find(({ node }) => node === detach).text = '\n  _windowsDetachChild(child: any) { removeNativeChild((this as any)._view, child); }\n';
  }
  const output = apply(file, edits)
    .replace('[ViewBase.prototype, TextBase.prototype]', '[ViewBase.prototype]')
    .replace('const setNative = proto[property.setNative];', "const setNative = Reflect.get(proto, property.setNative);\n      if (typeof setNative !== 'function') continue;");
  const optionalReferences = output.match(images
    ? /.*\b(?:TextNode|TextBase|ButtonBase|frameworkRegistry|reconcileTextRuns|MasonTextNode|innerHTML)\b.*/g
    : /.*\b(?:TextNode|TextBase|ButtonBase|ImageBase|frameworkRegistry|reconcileTextRuns|MasonTextNode|innerHTML)\b.*/g);
  if (optionalReferences) {
    throw new Error(`The layout ViewBase projection still references optional text/HTML implementation:\n${optionalReferences.join('\n')}`);
  }
  return output;
}

export function profileTreeSource(platform, { images = false, inputs = false, rich = false, buttons = false, lists = false, mobile = false } = {}) {
  const file = parse(platform === 'types' ? 'tree/index.d.ts' : `tree/index.${platform}.ts`);
  const [tree] = required(file.statements, ['Tree'], file);
  const keep = new Set(['_base', '_tree', 'constructor', 'instance', 'native', 'createView', 'createScrollView', 'preflight']);
  if (images) keep.add('createImageView');
  if (rich) for (const member of ['createTextView', 'createTextNode', 'createBr']) keep.add(member);
  if (buttons) keep.add('createButtonView');
  if (lists) for (const member of ['createList', 'createListItem']) keep.add(member);
  if (inputs) {
    keep.add('createInputView');
    keep.add('createTextArea');
  }
  const edits = tree.members.filter((node) => !keep.has(nameOf(node, file))).map((node) => ({ node }));
  for (const node of file.statements) {
    if ((!rich && ts.isEnumDeclaration(node) && nameOf(node, file) === 'TextType') ||
      (!inputs && ts.isImportDeclaration(node) && node.moduleSpecifier.text === '..')) edits.push({ node });
    if (platform === 'linux' && ts.isImportDeclaration(node) && node.moduleSpecifier.text === '../native.linux') {
      const names = node.importClause.namedBindings.elements.map((element) => element.name.text).filter((name) =>
        ['Mason', 'View', ...(rich ? ['Text', 'TextNode', 'Br'] : []), ...(images ? ['Image'] : []),
          ...(inputs ? ['Input', 'TextArea'] : []), ...(lists ? ['Li', 'List'] : [])].includes(name));
      edits.push({ node, text: '\nimport { ' + names.join(', ') + " } from '../native.linux';" });
    }
  }
  if (images && platform === 'types' && !mobile) {
    const [factory] = required(tree.members, ['createImageView'], file);
    edits.push({ node: factory, text: '\n  createImageView(context: globalAndroid.content.Context): org.nativescript.mason.masonkit.Img;' });
  }
  if (inputs && platform === 'types' && !mobile) {
    const [input] = required(tree.members, ['createInputView'], file);
    edits.push({ node: input, text: '\n  createInputView(context?: globalAndroid.content.Context, type?: InputType): org.nativescript.mason.masonkit.Input;' });
  }
  const output = apply(file, edits);
  return mobile && platform === 'types' ? output.replaceAll('MasonListItem', 'MasonLi') : output;
}

export function desktopHtmlSource({ images, inputs, buttons }) {
  const file = parse('inner-html-builder.ts');
  const disabled = [
    ...(!images ? ['img'] : []), ...(!inputs ? ['input', 'textarea'] : []), ...(!buttons ? ['button'] : []),
  ];
  const [create] = required(file.statements, ['create'], file);
  const [classes] = required(file.statements, ['CLASSES'], file);
  const cases = create.body.statements.find(ts.isSwitchStatement).caseBlock.clauses;
  const tags = classes.declarationList.declarations[0].initializer;
  return apply(file, [
    ...file.statements.filter((node) => ts.isImportDeclaration(node) && disabled.includes(node.moduleSpecifier.text.slice(2))),
    ...cases.filter((node) => ts.isCaseClause(node) && disabled.includes(node.expression.text)),
  ].map((node) => ({ node })).concat({
    node: tags, text: ' {\n' + tags.properties.filter((node) => !disabled.includes(nameOf(node, file)))
      .map((node) => '  ' + node.getText(file) + ',\n').join('') + '}',
  }));
}

export function linuxFacadeSource(features) {
  const enabled = new Set(features);
  const file = parse('native.linux.ts');
  const classes = new Set([
    ...(!enabled.has('inputs') ? ['EditableElement', 'Input', 'TextArea'] : []),
    ...(!enabled.has('rich-text') ? ['Text', 'TextNode', 'Br'] : []),
    ...(!enabled.has('images') ? ['Image'] : []), ...(!enabled.has('lists') ? ['Li', 'List'] : []),
  ]);
  const [lookup, namespace, view] = required(file.statements, ['classForKind', 'Namespace', 'View'], file);
  const cases = lookup.body.statements.find(ts.isSwitchStatement).caseBlock.clauses;
  const properties = namespace.declarationList.declarations[0].initializer;
  const edits = [
    ...file.statements.filter((node) => ts.isClassDeclaration(node) && classes.has(nameOf(node, file))),
    ...cases.filter((node) => ts.isCaseClause(node) &&
      (classes.has(node.expression.name?.text) || (!enabled.has('buttons') && node.expression.name?.text === 'Button'))),
    ...(!enabled.has('web-elements') ? view.members.filter((node) => ['Role', 'Open', 'Details'].includes(nameOf(node, file))) : []),
  ].map((node) => ({ node }));
  edits.push({ node: properties, text: ' { ' + properties.properties.filter((node) => !classes.has(nameOf(node, file)))
    .map((node) => node.getText(file)).join(', ') + ' }' });
  if (enabled.has('rich-text') && !enabled.has('buttons')) {
    const [text] = required(file.statements, ['Text'], file);
    edits.push(...required(text.members, ['CreateButton'], file).map((node) => ({ node })));
  }
  if (!enabled.has('rich-text')) {
    const [flags] = required(file.statements, ['TEXT_FLAGS'], file);
    edits.push({ node: flags });
    const loop = file.statements.find((node) => ts.isForOfStatement(node) && node.expression.getText(file) === 'Object.entries(TEXT_FLAGS)');
    if (!loop) throw new Error('GTK text flag registration changed.');
    edits.push({ node: loop });
  }
  return apply(file, edits);
}

export function windowsBridgeTypes({ inputs, images, rich, buttons, lists, web }) {
  const file = parse('typings/windows.d.ts');
  const namespace = file.statements.find(ts.isModuleDeclaration);
  const members = namespace.body.body.statements;
  const classes = [
    ...(!inputs ? ['Input', 'TextArea'] : []), ...(!images ? ['Image'] : []),
    ...(!rich ? ['Text', 'TextNode', 'Br'] : []), ...(!buttons ? ['Button'] : []),
    ...(!lists ? ['Li', 'List'] : []),
  ];
  const edits = required(members, classes, file).map((node) => ({ node }));
  const [mason, view, text] = required(members, ['Mason', 'View', 'Text'], file);
  const factories = [
    ...(!rich ? ['CreateTextNode', 'CreateLineBreakNode'] : []),
    ...(!images ? ['CreateImageNode'] : []), ...(!buttons ? ['CreateButtonNode'] : []),
    ...(!lists && !web ? ['CreateListItemNode'] : []),
  ];
  edits.push(...required(mason.members, factories, file).map((node) => ({ node })));
  if (!web) edits.push(...required(view.members, ['Role', 'Open', 'Details'], file).map((node) => ({ node })));
  if (rich && !buttons) edits.push(...required(text.members, ['CreateButton'], file).map((node) => ({ node })));
  return apply(file, edits);
}

export function layoutTypes({ inputs = false } = {}) {
  const file = parse('index.d.ts');
  // The existing layout aliases have no widget dependencies. Keep their text unchanged.
  const aliases = file.statements.filter((node) =>
    (ts.isTypeAliasDeclaration(node) && (inputs || node.name.text !== 'InputType')) || ts.isModuleDeclaration(node));
  return "import type { Color, CoreTypes } from '@nativescript/core';\nimport type { LengthPercentage } from '@nativescript/core/css/parser';\n" + aliases.map((node) => node.getFullText(file)).join('\n');
}

export function androidRichCommonSource(features) {
  const file = parse('common.ts');
  const [view] = required(file.statements, ['ViewBase'], file);
  const remove = [
    ...(!features.includes('html') ? ['windowsInnerHTML', 'setWindowsInnerHTML'] : []),
    ...(!features.includes('buttons') ? ['ButtonBase'] : []),
    ...(!features.includes('images') ? ['srcProperty', 'ImageBase'] : []),
    ...(!features.includes('inputs') ? ['InputEvent', 'CompositionEvent', 'KeyboardEvent'] : []),
  ];
  const edits = required(file.statements, remove, file).map((node) => ({ node }));
  if (!features.includes('html')) {
    edits.push(...view.members.filter((member) => nameOf(member, file) === 'innerHTML').map((node) => ({ node })));
  }
  if (!features.includes('inputs')) {
    const [wrap] = required(file.statements, ['wrapNativeEvent'], file);
    edits.push({ node: wrap, text: '\nfunction wrapNativeEvent(type: string): Event {\n  return POINTER_EVENTS.has(type) ? new PointerEvent() : new Event();\n}\n' });
  }
  if (!features.includes('images')) {
    edits.push(...file.statements.filter((node) => ts.isExpressionStatement(node) && node.getText(file).startsWith('srcProperty.register(')).map((node) => ({ node })));
  }
  let output = apply(file, edits);
  if (!features.includes('buttons')) output = output.replace(' && !(child instanceof ButtonBase)', '').replace(' || child instanceof ButtonBase', '');
  return output;
}

export function androidProfileElementsSource(widgets, web) {
  const file = parse('elements.ts');
  const [inventory, isContainer, registry] = required(file.statements, ['MASON_ELEMENTS', 'isMasonContainer', 'getMasonKitElements'], file);
  const imports = file.statements.filter(ts.isImportDeclaration);
  const tags = widgets.flatMap(({ name }) => name.split(', '));
  const leaves = tags.filter((tag) => ['Br', 'Img', 'Input', 'TextArea'].includes(tag));
  const entries = ['View', 'Scroll', ...tags].map((tag) => `  ['${tag}', ${tag}],`);
  const importsText = [
    "import { View } from './view';",
    "import { Scroll } from './scroll';",
    ...widgets.map(({ name, directory }) => `import { ${name} } from './${directory}';`),
  ].join('\n');
  const edits = [
    { node: imports[0], text: importsText },
    ...(!web ? [{ node: imports[1] }] : []),
    { node: inventory, text: `\nconst MASON_ELEMENTS: Array<[string, ElementClass]> = [\n${entries.join('\n')}\n];\n` },
  ];
  const [leafCheck] = isContainer.body.statements.filter(ts.isIfStatement);
  edits.push({ node: leafCheck, text: leaves.length ? `\n  if (${leaves.map((tag) => `cls === ${tag}`).join(' || ')}) return false;` : '' });
  if (!web) {
    const branch = registry.body.statements.find((node) => ts.isIfStatement(node) && node.expression.getText(file) === 'web');
    if (!branch) throw new Error('Review the web element registration boundary.');
    edits.push({ node: branch });
  }
  return apply(file, edits);
}
