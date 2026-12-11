import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fullSourceRoot, workspaceRoot } from './sources.mjs';
import { SwiftSource, replaceOnce } from './swift-source.mjs';

export const iosSourceRoot = resolve(fullSourceRoot, 'src-native/mason-ios/Mason/Mason');
export const iosHostFiles = Object.freeze([
  'Background.swift', 'BackgroundBuffer.swift', 'BackgroundBufferReader.swift', 'BackgroundParser.swift', 'Border.swift', 'BorderParser.swift',
  'BoxShadowRenderer.swift', 'ClipPath.swift', 'ClipPathBuffer.swift', 'FilterBuffer.swift', 'Constants.swift', 'CSSFilters.swift',
  'Enums.swift', 'Extensions.swift', 'MasonCompat.swift', 'MasonElement.swift',
  'MasonEvent.swift', 'MasonEventTarget.swift', 'MasonGestureRecognizer.swift',
  'MasonLayout.swift', 'MasonLine.swift', 'MasonNode.swift', 'MasonPoint.swift',
  'MasonPointerEvents.swift', 'MasonPositioning.swift', 'MasonRect.swift', 'MasonShadowLayer.swift', 'MasonSize.swift',
  'MasonStyle.swift', 'MasonUIView.swift', 'Mask.swift', 'MaxSizing.swift',
  'MeasureOutput.swift', 'MinMax.swift', 'MinSizing.swift', 'NativeHelpers.swift',
  'NineSlice.swift', 'NineSliceBuffer.swift', 'NodeUtils.swift', 'NSCMason.swift', 'Scroll.swift',
  'Shadow.swift', 'ShadowBuffer.swift', 'StyleWrite.swift', 'SvgBuffer.swift', 'SvgBufferReader.swift', 'SvgParser.swift', 'SvgText.swift', 'SwiftHelpers.swift', 'TrackSizingFunction.swift',
  'platform/Platform.swift', 'platform/ScrollSupport.swift', 'platform/ScrollView.swift',
]);

function declarationText(source, name) {
  const nodes = source.declarations(name);
  if (nodes.length !== 1) throw new Error(`Missing shared Swift declaration: ${name}`);
  return source.lines.slice(nodes[0].first, nodes[0].last + 1).join('\n');
}

export const iosInputFiles = Object.freeze([
  'MasonInput.swift', 'MasonTextArea.swift', 'input/MasonCheckboxInput.swift', 'input/MasonDateInput.swift',
  'input/MasonFileInput.swift', 'input/MasonNumberInput.swift', 'input/MasonPasswordInput.swift',
  'input/MasonRadioInput.swift', 'input/MasonRangeInput.swift', 'input/MasonTextInput.swift',
]);

const richFiles = ['Br.swift', 'text/MasonText.swift', 'text/MasonTextNode.swift', 'text/TextEngine.swift',
  'text/SpacingTrim.swift', 'text/VerticalText.swift'];

export function projectIosRichSources(features, files) {
  const selected = new Set(features);
  const excluded = new Set();
  const omit = (feature, names) => {
    if (!selected.has(feature)) for (const name of names) excluded.add(name);
  };
  omit('inputs', [...iosInputFiles, 'platform/Inputs+AppKit.swift', 'platform/TextInputs+AppKit.swift']);
  omit('images', ['Img.swift']);
  omit('buttons', ['Button.swift']);
  omit('lists', ['MasonList.swift', 'MasonLi.swift', 'platform/MasonList+AppKit.swift']);
  omit('web-elements', ['Details.swift']);
  omit('html', ['HTMLParser.swift', 'MasonDocument.swift']);
  for (const file of richFiles) if (!files.includes(file)) throw new Error(`Missing rich-text source ${file}`);
  return files.filter((file) => file.endsWith('.swift') && !excluded.has(file));
}

export function projectIosRichSource(name, features) {
  const [inputs, images, buttons, lists, web, html] =
    ['inputs', 'images', 'buttons', 'lists', 'web-elements', 'html'].map((feature) => features.includes(feature));
  const widgets = new Set([
    ...(!inputs ? ['MasonInput'] : []), ...(!images ? ['Img'] : []),
    ...(!buttons ? ['Button'] : []), ...(!lists ? ['MasonLi', 'MasonList'] : []),
  ]);
  const source = new SwiftSource(resolve(iosSourceRoot, name));
  if (name === 'ClipPath.swift') {
    for (const node of source.nodes.filter((node) => node.kind === 'extension_decl' && widgets.has(node.name))) source.edit(node);
  }
  if (name === 'MasonPointerEvents.swift') {
    // The Swift parser does not emit spans inside this file's iOS-only block.
    for (const widget of widgets) {
      const first = source.lines.indexOf(`extension ${widget} {`);
      const last = source.lines.indexOf('}', first);
      if (first < 0 || last <= first) throw new Error(`Pointer-event extension changed for ${widget}.`);
      source.edit({ first, last });
    }
  }
  if (name === 'NSCMason.swift') {
    const factories = [
      ...(!images ? ['createImageView()', 'createImageNode()'] : []),
      ...(!inputs ? ['createInput(_:)', 'createTextArea()'] : []),
      ...(!buttons ? ['createButton()', 'createButtonNode()'] : []),
      ...(!lists ? ['createListView(isOrdered:)', 'createListItemNode(measure:)', 'createListItemNode()', 'createListItem()'] : []),
      ...(!html ? ['htmlParser', 'createDocument()'] : []),
    ];
    for (const factory of factories) source.remove(factory);
    if (!web) source.statement('if event.type == "click" && !event.defaultPrevented');
  }
  if (name === 'MasonNode.swift' && !html) {
    for (const member of ['document', 'assignedInnerHTML', 'htmlAttributes']) source.remove(member);
  }
  if (name === 'NodeUtils.swift' && !html) {
    source.replace('invalidateLayout(_:)', `  static func invalidateLayout(_ node: MasonNode) {
    node.markDirty()
    MasonViewKind.element(node.getRootNode().view)?.setNeedsLayoutPass()
  }`);
  }
  if (name === 'MasonPositioning.swift' && !html) {
    source.replace('rootView(of:)', '  static func rootView(of node: MasonNode) -> UIView? { node.getRootNode().view }');
  }
  if (name === 'MasonElement.swift') {
    if (!html) {
      source.remove('innerHTML', 2);
      source.statement('if root.type == .document');
    }
    if (!buttons) source.statement('if let button = obj as? Button');
  }
  if (name === 'Extensions.swift') {
    for (const member of [
      ...(!html ? ['mason_innerHTML', 'getInnerHTML(_:)', 'setInnerHTML(_:_:)' ] : []),
      ...(!web ? ['mason_detailsRole', 'mason_detailsOpen'] : []),
    ]) source.remove(member);
  }
  if (name === 'MasonUIView.swift' && !web) {
    const first = source.lines.findIndex((line) => line.trim() === '// MARK: Accessibility');
    const last = source.lines.findIndex((line, index) => index > first && line.trim().startsWith('private func drawListItemMarkers('));
    if (first < 0 || last <= first) throw new Error('MasonUIView summary accessibility boundary changed.');
    source.edit({ first, last: last - 1 });
  }
  if (name === 'MasonStyle.swift') {
    if (!inputs) {
      source.statement('if changed.contains(.display) {');
      source.statement('if let input = node.view as? MasonInput, input.interceptDisplayWhileHidden');
    }
    if (!web) source.statement('if node.detailsRole == MasonDetails.summary');
  }
  if (name === 'text/TextEngine.swift' && !buttons) source.statement('if container is Button');
  let text = source.result();
  if (name === 'NSCMason.swift' && !html) text = replaceOnce(text, '      HTMLParser.refreshViewportStyles()', '');
  if (name === 'MasonUIView.swift' && !web) text = replaceOnce(text, 'MasonDetails.marker(for: item)', '""');
  if (['MasonStyle.swift', 'MasonElement.swift'].includes(name) && !web) text = replaceOnce(text, ' || MasonDetails.isHidden(node)', '');
  if (name === 'MasonStyle.swift' && !images) {
    text = replaceOnce(text, '          (node.view as? Img)?.masonLayer.setNeedsLayout()\n', '');
    text = replaceOnce(text, '        (node.view as? Img)?.masonLayer.setNeedsLayout()\n', '');
  }
  if (name === 'text/MasonText.swift' && !inputs) text = replaceOnce(text, 'view is MasonInput && engine.verticalWritingMode != 0 ? .pi / 2 : 0', '0');
  if (name === 'Details.swift') {
    if (!buttons) text = replaceOnce(text, 'view is Button || ', '');
    if (!inputs) text = replaceOnce(text, 'view is MasonInput || view is MasonTextArea || ', '');
  }
  if (name === 'HTMLParser.swift') {
    // Disabled tags take the parser's existing generic-view path.
    if (!images) {
      text = replaceOnce(text, `    case "img":
      let img = mason.createImageView()
      if let src = attributes["src"] {
        img.src = src
      }
      applyAttributes(attributes, to: img)
      created.append(img)
      return img.node
`, '');
      text = replaceOnce(text, `      case "src":
        if let img = element as? Img {
          img.src = value
        }
`, '');
    }
    if (!buttons) text = replaceOnce(text, `    case "button":
      element = mason.createButton()
`, '');
    if (!inputs) {
      text = replaceOnce(text, `    case "input":
      let inputType = mapInputType(attributes["type"])
      element = mason.createInput(inputType)

    // Multi-line text input
    case "textarea":
      element = mason.createTextArea()
`, '');
      const first = text.indexOf('      case "value":');
      const last = text.indexOf('      default:', first);
      if (first < 0 || last < first || !text.slice(first, last).includes('case "disabled":')) throw new Error('HTML input attributes changed.');
      text = text.slice(0, first) + `      case "disabled":
        (element as? UIControl)?.isEnabled = false
` + text.slice(last);
    }
  }
  return text;
}

export function projectIosSource(name, { images = false, inputs = false } = {}) {
  const source = new SwiftSource(resolve(iosSourceRoot, name));
  if (name === 'NSCMason.swift') {
    source.remove('htmlParser');
    for (const node of source.nodes.filter((node) => node.kind === 'func_decl' && node.name?.startsWith('create') && !['createView()', 'createMaterialView()', 'createScrollView()', 'createNode()', 'createNode(measure:)',
      ...(images ? ['createImageView()', 'createImageNode()'] : []),
      ...(inputs ? ['createInput(_:)', 'createTextArea()'] : [])].includes(node.name))) source.edit(node);
    source.statement('if event.type == "click" && !event.defaultPrevented');
  }
  if (name === 'MasonNode.swift') {
    for (const signature of [
      'invalidateDescendantTextViews(_:_:)', 'invalidateDescendantTextViews(_:_:_:)',
      'invalidateDescendantTextViews(inheritedBy:_:_:)', 'document', 'assignedInnerHTML', 'htmlAttributes',
      ...(inputs ? [] : ['invalidateDescendantDefaultAttributes(_:)', 'invalidateDefaultAttributes()', 'getDefaultAttributes()',
        '_buildDefaultAttributes()', 'getDecorationColor()', 'spaceAdvance(_:)', '_cachedDefaultAttributes', '_defaultAttrsStyleVersion', 'notInheritedTextKeys']),
      'retainedView', 'isUnderTextContainer', 'syncRetainedView()',
      'init(dataNode:)', 'init(masonLineBreak:)', 'init(masonButton:)',
      ...(images ? [] : ['init(masonImage:)']),
      'init(textNode:_:)', 'init(listItem:)', 'init(listItem:measureFunc:)',
    ]) source.remove(signature);
    if (inputs) {
      source.statement('if let view = view as? MasonText {');
      source.statement('switch(type){', '', 'switch_stmt');
      source.statement('if spacingTrim != 0 && spacingTrim != 6');
      source.statement('if style.resolvedWritingMode != 0');
    }
    source.replace('view', '  internal weak var view: UIView? = nil');
    source.statement('for child in children where child.retainedView != nil', '', 'for_each_stmt');
    const extension = source.nodes.filter((node) => node.kind === 'extension_decl' && node.name === 'MasonNode');
    if (extension.length !== 1) throw new Error('MasonNode child/measure extension changed.');
    const retained = ['getChildAt(_:)', 'setChildren(value:)', 'removeAllChildren()', 'removeMeasureFunction()', 'setMeasureFunction(_:)', 'setDefaultMeasureFunction()', 'measureFunction(_:_:_:)'];
    const children = readFileSync(resolve(workspaceRoot, 'tools/masonkit-profiles/ios-node-children.swift'), 'utf8');
    source.edit(extension[0], children + '\nextension MasonNode {\n' + retained.map((name) => declarationText(source, name)).join('\n') + '\n}\n');
  }
  if (name === 'MasonElement.swift') {
    for (const signature of ['innerHTML', 'append(text:)', 'append(texts:)', 'prepend(string:)', 'prepend(strings:)', 'addChildAt(text:_:)', 'replaceChildAt(text:_:)' ]) source.remove(signature, 2);
    source.remove('getDefaultAttributes()');
    source.replace('rootLayoutElement()', '  private func rootLayoutElement() -> MasonElement? { MasonViewKind.element(node.getRootNode().view) }');
    source.replace('addView(_:)', '  public func addView(_ view: UIView) { addView(view, at: -1) }');
    source.replace('addView(_:at:)', `  public func addView(_ view: UIView, at: Int) {
    if view.superview == uiView { return }
    node.addChildAt(node.mason.nodeForView(view), at)
  }`);
    const prepend = source.declarations('prepend(nodes:)');
    if (prepend.length !== 2) throw new Error('MasonElement prepend boundary changed.');
    source.edit(prepend[1], '  public func prepend(nodes: [MasonNode]) { for child in nodes.reversed() { node.addChildAt(child, 0) } }');
    source.statement('if let parentText = parentText, let childText');
    source.statement('if let view = view as? MasonText {');
    source.statement('if(isTextView){');
    source.remove('isTextContainer(_:)');
    source.remove('textContainer(_:)');
    source.remove('textBit');
  }
  if (name === 'MasonUIView.swift') {
    for (const signature of [
      'hasListMarkers', 'drawListItemMarkers(in:)',
      'listStyleType(list:item:preflight:)', 'isInside(list:item:)', 'insideMarker(for:)',
      'resolveListStyleTypeFor(_:)', 'drawMarkerText(_:font:color:right:baseline:in:)', 'drawMarkerFor(listItem:in:position:)',
    ]) source.remove(signature);
    source.statement('if hasListMarkers {');
    const first = source.lines.findIndex((line) => line.trim() === '// MARK: Accessibility');
    const last = source.lines.findIndex((line, index) => index > first && line.trim().startsWith('private func drawListItemMarkers('));
    if (first < 0 || last <= first || !source.lines.slice(first, last).some((line) => line.includes('var isSummary:'))) {
      throw new Error('MasonUIView summary accessibility boundary changed.');
    }
    source.edit({ first, last: last - 1 });
  }
  if (name === 'MasonStyle.swift') {
    source.statement('if node.detailsRole == MasonDetails.summary');
    if (!inputs) {
      source.statement('if changed.contains(.display) {');
      source.statement('if let input = node.view as? MasonInput, input.interceptDisplayWhileHidden');
    }
    source.statement('if filter.isEmpty != oldValue.isEmpty, let parent');
    source.statement('if changed.contains(StateKeys.display.union');
    const imageUpdates = source.nodes.filter((node) => node.kind === 'if_stmt' && source.lines[node.first].includes('if state.contains(.objectPosition)'));
    if (imageUpdates.length !== 2) throw new Error('Image-style callbacks changed.');
    if (!images) imageUpdates.forEach((node) => source.edit(node));
  }
  if (name === 'NodeUtils.swift') {
    source.replace('invalidateLayout(_:)', `  static func invalidateLayout(_ node: MasonNode) {
    node.markDirty()
    MasonViewKind.element(node.getRootNode().view)?.setNeedsLayoutPass()
  }`);
    const guards = source.nodes.filter((node) => node.kind === 'if_stmt' && source.lines[node.first].includes('MasonViewKind.textContainer(parent)'));
    if (guards.length !== 3) throw new Error('NodeUtils text-parent boundary changed.');
    guards.forEach((node) => source.edit(node));
  }
  if (name === 'Extensions.swift') {
    for (const signature of [
      'mason_innerHTML', 'mason_detailsRole', 'mason_detailsOpen', 'append(_:text:)', 'append(_:texts:)',
      'prepend(_:text:)', 'prepend(_:texts:)', 'addChildAt(_:text:index:)', 'replaceChildAt(_:text:index:)',
      'mason_append(text:)', 'mason_append(texts:)', 'mason_prepend(text:)', 'mason_prepend(texts:)',
      'mason_addChildAt(text:_:)', 'mason_replaceChildAt(text:_:)',
      'getInnerHTML(_:)', 'setInnerHTML(_:_:)',
    ]) source.remove(signature);
    for (const signature of ['mason_prepareStyleSlot()', 'mason_writableStyleValues()']) {
      const node = source.declarations(signature);
      if (node.length !== 1) throw new Error(`Extensions ${signature} boundary changed.`);
      const original = source.lines.slice(node[0].first, node[0].last + 1).join('\n');
      source.edit(node[0], original.replaceAll(' ?? (self as? MasonText)?.node.style', ''));
    }
  }
  if (name === 'SwiftHelpers.swift') {
    for (const signature of ['append(_:text:)', 'append(_:texts:)', 'prepend(_:string:)', 'prepend(_:strings:)', 'addChildAt(_:text:_:)']) source.remove(signature);
  }
  if (name === 'MasonPositioning.swift') {
    source.replace('rootView(of:)', '  static func rootView(of node: MasonNode) -> UIView? { node.getRootNode().view }');
  }
  if (name === 'MasonGestureRecognizer.swift') {
    source.statement('if let text = v as? MasonText, text.inlineClickTarget');
    source.statement('if let text = view as? MasonText, text.inlineClickTarget');
  }
  if (name === 'MasonPointerEvents.swift') {
    source.statement('if view === hitView, let text = view as? MasonText');
    const first = source.lines.indexOf('extension MasonText {');
    const last = source.lines.lastIndexOf('#endif');
    const widgets = source.lines.slice(first, last).filter((line) => line.startsWith('extension '));
    const expected = ['MasonText', 'Button', 'Img', 'MasonInput', 'MasonLi', 'MasonList'].map((name) => `extension ${name} {`);
    if (first < 0 || last <= first || widgets.join() !== expected.join()) throw new Error('Pointer-event widget extensions changed.');
    const retained = ['Img', 'MasonInput'].filter((name) => name === 'Img' ? images : inputs);
    source.edit({ first, last: last - 1 }, retained.map((name) => {
      const start = source.lines.indexOf(`extension ${name} {`, first);
      const end = source.lines.indexOf('}', start);
      if (start < first || end >= last) throw new Error(`Pointer-event extension changed for ${name}.`);
      return source.lines.slice(start, end + 1).join('\n');
    }).join('\n\n'));
  }
  if (name === 'ClipPath.swift') {
    const extensions = source.nodes.filter((node) => node.kind === 'extension_decl' && ['MasonText', 'Button', 'Img', 'MasonInput', 'MasonLi', 'MasonList'].includes(node.name));
    if (extensions.length !== 6) throw new Error('ClipPath widget extensions changed.');
    extensions.filter((node) => !(images && node.name === 'Img') && !(inputs && node.name === 'MasonInput')).forEach((node) => source.edit(node));
  }
  let text = source.result();
  const replacements = {
    'MasonNode.swift': [
      ...(inputs ? [
        ['    var type = MasonTextType.None\n', ''],
        ['    let spacingTrim = style.resolvedTextSpacingTrim\n', ''],
        ['if lineBox == 0 && (!TextEngine.isInlineTextType(type) || isAnonymous) {', 'if lineBox == 0 {'],
      ] : []),
      ['      syncRetainedView()', ''],
      ['  // `view` above is weak and only the view hierarchy keeps it alive. A text container draws its\n  // children or attaches them at layout, so while under one the node holds its own view.', ''],
      ['    // A child under a text container keeps its own view alive, and the view owns that node:\n    // release the pair with this parent.', ''],
    ],
    'NSCMason.swift': [['      HTMLParser.refreshViewportStyles()', '']],
    'MasonElement.swift': [
      ['if let view = node.view, !(view is MasonBr.FakeView) {', 'if let view = node.view {'],
      [' || MasonDetails.isHidden(node)', ''],
      [' && !(view.superview is MasonText)', ''],
      ['    let parentText = MasonViewKind.textContainer(node.view)\n', ''],
      ['    var isTextView = false\n    var realLayout = layout\n    var hasWidthConstraint: Bool = false\n    var hasHeightConstraint: Bool = false', '    let realLayout = layout'],
      ['    if let text = view.superview as? MasonText, text.ownsInlineBox(view) {\n      text.placeInlineBox(node, view, newFrame)\n    } else if view.transform.isIdentity', '    if view.transform.isIdentity'],
      ['    if obj is TextContainer { b |= textBit }', ''],
    ],
    'MasonUIView.swift': [
      ['    MasonNode.invalidateDescendantTextViews(inheritedBy: node, low, high)', ''],
      ...(inputs ? [] : [['    MasonNode.invalidateDescendantDefaultAttributes(node)', '']]),
      ['    let hasListMarkers = self.hasListMarkers', ''],
    ],
    'Scroll.swift': [
      ['    MasonNode.invalidateDescendantTextViews(inheritedBy: node, low, high)', ''],
      ...(inputs ? [] : [['    MasonNode.invalidateDescendantDefaultAttributes(node)', '']]),
    ],
    'MasonStyle.swift': [[' || MasonDetails.isHidden(node)', '']],
    'Background.swift': [
      ['if let text = view as? MasonText {\n      path.addPath(text.engine.glyphOutlinePath(), transform: transform)', 'if let text = view as? MasonBackgroundGlyphProvider {\n      path.addPath(text.masonBackgroundGlyphPath(), transform: transform)'],
      ['if sub is MasonText { sub.backingLayer.displayIfNeeded() }', 'if sub is MasonBackgroundGlyphProvider { sub.backingLayer.displayIfNeeded() }'],
    ],
    'NineSlice.swift': [['      (view as? MasonText)?.textLayer.setNeedsDisplay()', '']],
  };
  for (const [before, after] of replacements[name] ?? []) text = replaceOnce(text, before, after);
  if (name === 'MasonUIView.swift') {
    if (text.split(' || hasListMarkers').length !== 4) throw new Error('UIView list-marker branches changed.');
    text = text.replaceAll(' || hasListMarkers', '');
  }
  return text;
}

export const backgroundGlyphProtocol = `import UIKit
/// Optional glyph outlines for text-clipped backgrounds. Layout profiles can accept a glyph provider.
@objc public protocol MasonBackgroundGlyphProvider {
  func masonBackgroundGlyphPath() -> CGPath
}
`;
