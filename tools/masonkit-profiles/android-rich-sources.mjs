import { readFileSync } from 'node:fs';
import { KotlinSource, parseKotlinSources } from './kotlin-source.mjs';
import { nativeFiles, nativeSource } from './sources.mjs';

/** Keep the full text host, then remove widget and parser references before compilation. */
export function projectAndroidRichSources(features) {
  const enabled = new Set(features);
  const inputs = enabled.has('inputs');
  const images = enabled.has('images');
  const buttons = enabled.has('buttons');
  const lists = enabled.has('lists');
  const web = enabled.has('web-elements');
  const html = enabled.has('html');
  const omitted = new Set([
    ...(!inputs ? ['Input.kt', 'TextArea.kt', 'HueTrackDrawable.kt', 'SaturationValueView.kt', 'events/InputEvent.kt', 'events/FileInputEvent.kt'] : []),
    ...(!images ? ['Img.kt'] : []),
    ...(!buttons ? ['Button.kt'] : []),
    ...(!lists ? ['ListView.kt', 'Li.kt'] : []),
    ...(!web ? ['Details.kt'] : []),
    ...(!html ? ['HTMLParser.kt'] : []),
  ]);
  const edits = {
    'Mason.kt'(source) {
      const remove = [
        ...(!inputs ? ['createInput', 'createTextArea'] : []),
        ...(!images ? ['createImageNode', 'createImageView'] : []),
        ...(!buttons ? ['createButton', 'createButtonNode', 'createTextEngineButtonNode'] : []),
        ...(!lists ? ['createListView', 'createListItem', 'createListItemNode'] : []),
        ...(!html ? ['mHtmlParser', 'getHtmlParser'] : []),
      ];
      for (const name of remove) source.remove(name, 'Mason');
      if (!web) source.branch('event.type == "click" && !event.defaultPrevented');
    },
    'Element.kt'(source) {
      if (!html) source.remove('innerHTML', 'Element');
      if (!web) {
        source.remove('detailsRole', 'Element');
        source.remove('detailsOpen', 'Element');
        source.branch('node.detailsHidden || node.layoutParent?.detailsRole == Details.DETAILS');
      }
      if (!inputs) source.branch('view is Input', { otherwise: true });
    },
    'Style.kt'(source) {
      if (!inputs) {
        source.branch('(node.view as? Input)?.interceptDisplayWhileHidden(value) == true');
        source.branch('StateKeys.hasFlag(low, high, StateKeys.DISPLAY)');
      }
      if (!web) source.branch('node.detailsRole == Details.SUMMARY');
    },
    'TextView.kt'(source) {
      if (!inputs) source.branch('view is Input');
    },
    'TextEngine.kt'(source) {
      if (!buttons) {
        for (const node of source.nodes.filter((node) => node.kind === 'KtIfExpression' && node.name === 'container !is Button')) {
          source.edit(node, source.text.slice(node.start, node.end).replace('if (container !is Button)', 'run'));
        }
      }
    },
    'Scroll.kt': removeDetailsAccessibility('Scroll'),
    'View.kt': removeDetailsAccessibility('View'),
    'HTMLParser.kt'(source) {
      if (!inputs) source.remove('mapInputType', 'HTMLParser');
    },
  };

  function removeDetailsAccessibility(owner) {
    return (source) => {
      if (web) return;
      source.remove('onInitializeAccessibilityNodeInfo', owner);
      source.remove('performAccessibilityAction', owner);
    };
  }

  const names = nativeFiles().filter((name) =>
    /\.(?:kt|java)$/.test(name) && !omitted.has(name) && (inputs || !name.startsWith('input/')));
  const files = names.filter((name) => Object.hasOwn(edits, name)).map((name) => nativeSource(name));
  const parsed = parseKotlinSources(files);
  const disabledTag = (tag) => `"${tag}" -> error("MasonKit HTML tag <${tag}> requires a disabled feature")`;

  return names.map((name) => {
    const file = nativeSource(name);
    const edit = edits[name];
    let text;
    if (edit) {
      const source = new KotlinSource(file, parsed[file]);
      edit(source);
      text = source.result();
    } else {
      text = readFileSync(file, 'utf8');
    }
    if (name === 'Mason.kt' && !html) text = text.replace('    HTMLParser.refreshViewportStyles(this)', '');
    if (name === 'Element.kt' && !inputs) text = text.replace('view is TextContainer || view is TextArea', 'view is TextContainer');
    if (name === 'Element.kt' && !lists) text = text.replaceAll(' || view is ListView', '').replace('view !is Li && ', '');
    if (name === 'ViewUtils.kt' && !inputs) text = text.replaceAll('if (view is TextArea) 0f else ', '');
    if (name === 'TextView.kt' && !inputs) text = text.replace('if (view is Input && engine.isVerticalWritingMode) 90f else 0f', '0f');
    if (name === 'TextEngine.kt' && !buttons) text = text.replace(' && view.javaClass != Button::class.java', '');
    if (name === 'ListMarkers.kt' && !web) text = text.replace('return Details.marker(item)', 'return ""');
    if (name === 'Details.kt') {
      if (!buttons) text = text.replace('view is Button || ', '');
      if (!inputs) text = text.replace('view is Input || view is TextArea || ', '');
    }
    if (name === 'HTMLParser.kt') {
      if (!inputs) {
        text = text.replace(/"input" -> \{[^}]+\}/, disabledTag('input'))
          .replace('"textarea" -> mason.createTextArea(context)', disabledTag('textarea'))
          .replace(/^\s*is (?:Input|TextArea) -> .+$/gm, '');
      }
      if (!buttons) text = text.replace('"button" -> mason.createButton(context)', disabledTag('button'));
      if (!images) {
        text = text.replace(/"img" -> \{[\s\S]+?return img\.node\s+\}/, disabledTag('img'))
          .replace(/^\s*if \(element is Img\) \{[^}]+\}/m, '');
      }
    }
    return { name, text };
  });
}
