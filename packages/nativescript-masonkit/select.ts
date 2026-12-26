import { CSSType } from '@nativescript/core';
import { ViewBase } from './common';
import { defineAttribute, defineControl, flag, formPart_, syncStates } from './forms';
import { frameworkRegistry } from './framework-registry';
import { Input } from './input';
import { isMasonView_, native_, textNode_, textNodeProxied_ } from './symbols';
import type { InputType } from '.';

const isText = (node: any) => node?.nodeType === 3;

/** An element inside a `<select>`: it only describes the menu, so it has no native view. */
abstract class SelectPart extends ViewBase {
  get _hasGeneratedContent() {
    return false;
  }

  declare disabled: boolean;

  constructor() {
    super();
    this[isMasonView_] = true;
  }

  _setupUI() {}
  _tearDownUI() {}

  _attributeChanged() {
    this._changed();
  }

  _changed() {
    let at: any = this.parent;
    while (at && !(at instanceof Select)) at = at.parent;
    at?._optionsChanged();
  }

  insertBefore(child: any, reference: any) {
    // Whitespace between the tags.
    if (isText(child)) return;
    super.insertBefore(child, reference);
    this._changed();
  }

  _addViewCore(view: any, atIndex?: number) {
    super._addViewCore(view, atIndex);
    this._changed();
  }

  _removeViewCore(view: any) {
    super._removeViewCore(view);
    this._changed();
  }
}
defineAttribute(SelectPart as any, 'disabled', false, flag);

/** Reports what a renderer writes to a text node after it was added. */
function watchText(node: any, option: Option) {
  // What the shared text proxy hands new text to: here nothing draws it.
  node[textNode_] = { setData() {}, data: '', Data: '' };
  (option as any)._installTextNodeProxy(node);
}

/** `<option>`: a choice in a `<select>`. */
@CSSType('option')
export class Option extends SelectPart {
  declare label: string;
  private _nodes: any[] = [];
  private _ownText: string | undefined;
  private _value: string | undefined;

  /** Chosen when nothing else is, and after a form reset: the `selected` attribute. */
  defaultSelected = false;

  /** What's shown, with its white space collapsed. */
  get text(): string {
    const text = this._ownText ?? this._nodes.map((node) => node.data ?? node.text ?? '').join('');
    return String(text).replace(/\s+/g, ' ').trim();
  }

  set text(value: string) {
    // Some renderers only announce that a text child changed.
    const adapter = frameworkRegistry.find(this as never);
    const element = adapter && frameworkRegistry.getElement(this as never);
    const nodes = element ? adapter.getChildren(element).filter((node: any) => adapter.classify(node) === 'text') : [];
    if (nodes.length) this._nodes = nodes;
    this._ownText = nodes.length ? undefined : value == null ? '' : String(value);
    this._changed();
  }

  // @ts-ignore: an accessor over the base class's property
  get textContent(): string {
    return this.text;
  }

  set textContent(value: string) {
    this.text = value;
  }

  /** What the select's `value` is while this is chosen: its text, unless set. */
  get value(): string {
    return this._value ?? this.text;
  }

  set value(value: string) {
    this._value = value == null ? undefined : String(value);
    this._changed();
  }

  get selected(): boolean {
    const select = this._select();
    return select ? select.selectedOptions.includes(this) : this.defaultSelected;
  }

  set selected(value: boolean) {
    const select = this._select();
    const on = flag(value);
    if (!select?.isLoaded) this.defaultSelected = on;
    if (!select) return;
    if (select.isLoaded) select._choose(this, on);
    else this._changed();
  }

  get index(): number {
    return Math.max(0, this._select()?.options.indexOf(this) ?? 0);
  }

  private _select(): Select | null {
    const parent: any = this.parent instanceof OptGroup ? this.parent.parent : this.parent;
    return parent instanceof Select ? parent : null;
  }

  insertBefore(child: any, reference: any) {
    if (!isText(child)) return;
    this._nodes = this._nodes.filter((node) => node !== child);
    const at = this._nodes.indexOf(reference);
    this._nodes.splice(at < 0 ? this._nodes.length : at, 0, child);
    this._ownText = undefined;
    watchText(child, this);
    this._changed();
  }

  addChild(child: any) {
    this.insertBefore(child, null);
  }

  insertChild(child: any, atIndex: number) {
    this.insertBefore(child, this._nodes[atIndex]);
  }

  removeChild(child: any) {
    const at = this._nodes.indexOf(child);
    if (at < 0) return;
    this._nodes.splice(at, 1);
    child[textNodeProxied_] = false;
    child[textNode_] = undefined;
    this._changed();
  }

  removeChildren() {
    this._nodes = [];
    this._changed();
  }

  // The text proxy asks for a layout when a node's text changes.
  requestLayout() {
    this._changed();
  }
}
defineAttribute(Option, 'label', '', String);

/** `<optgroup>`: a titled group of options. */
@CSSType('optgroup')
export class OptGroup extends SelectPart {
  declare label: string;
}
defineAttribute(OptGroup, 'label', '', String);

const FIELD = '\x1f';
const ENTRY = '\x1e';
const clean = (text: string) => text.replace(/[\x00-\x1f]+/g, ' ');

/** `<select>`: the platform's menu of choices. */
@CSSType('select')
export class Select extends Input {
  /** Undefined while the default stands, null when nothing is chosen. */
  private _chosen: Option | null | undefined;
  /** A `value` no option has yet. */
  private _wanted: string | undefined;
  private _initial: string | undefined;
  private _begun = false;
  /** What the native menu lists, and the index it was last told or found to show. */
  private _listed: Option[] = [];
  private _entries = '';
  private _shown = -1;
  private _queued = false;

  constructor() {
    super();
    this.type = 'select' as InputType;
  }

  get options(): Option[] {
    const options: Option[] = [];
    for (const child of this._viewChildren as any[]) {
      if (child instanceof Option) options.push(child);
      else if (child instanceof OptGroup) for (const inner of child._viewChildren as any[]) if (inner instanceof Option) options.push(inner);
    }
    return options;
  }

  get length(): number {
    return this.options.length;
  }

  get selectedIndex(): number {
    this._readNative();
    return this._indexIn(this.options);
  }

  set selectedIndex(index: number) {
    this._readNative();
    this._chosen = this.options[index] ?? null;
    this._wanted = undefined;
    this._chosenChanged();
  }

  get selectedOptions(): Option[] {
    const option = this.options[this.selectedIndex];
    return option ? [option] : [];
  }

  // @ts-ignore: an accessor over the base class's property
  get value(): string {
    return this.selectedOptions[0]?.value ?? '';
  }

  /** Chooses the option with this value; one added later is chosen then. */
  set value(value: string) {
    this._readNative();
    this._wanted = value == null ? '' : String(value);
    this._chosen = undefined;
    if (!this._begun) this._initial = this._wanted;
    this._chosenChanged();
  }

  onLoaded() {
    super.onLoaded();
    this._begun = true;
  }

  initNativeView() {
    super.initNativeView();
    this._entries = '';
    this._push();
  }

  _choose(option: Option, on: boolean) {
    this._readNative();
    if (on) this._chosen = option;
    else if (this.options[this._indexIn(this.options)] === option) this._chosen = undefined;
    else return;
    this._wanted = undefined;
    this._chosenChanged();
  }

  _optionsChanged() {
    if (this._queued) return;
    this._readNative();
    this._queued = true;
    Promise.resolve().then(() => {
      this._push();
      syncStates(this);
    });
  }

  _resetValue() {
    this._chosen = undefined;
    this._wanted = this._initial;
    this._chosenChanged();
  }

  /** What a click on its label does. */
  _labelClicked() {
    this.focus();
    // The desktop opens it with a key or a click; touch has neither for a focused control.
    if (!__WINDOWS__ && !__LINUX__) this.showPicker();
  }

  // Its options have no native views.
  _addViewToNativeVisualTree(): boolean {
    return false;
  }

  _removeViewFromNativeVisualTree() {}

  insertBefore(child: any, reference: any) {
    if (isText(child)) return;
    super.insertBefore(child, reference);
  }

  _addViewCore(view: any, atIndex?: number) {
    super._addViewCore(view, atIndex);
    this._optionsChanged();
  }

  _removeViewCore(view: any) {
    super._removeViewCore(view);
    this._optionsChanged();
  }

  /** Takes over what the user chose. */
  private _readNative() {
    const native = this[native_] as any;
    if (!native || this._queued || !this._listed.length) return;
    const index = __ANDROID__ ? native.getSelectedIndex() : __APPLE__ ? native.selectedIndex : native.SelectedIndex;
    if (index === this._shown) return;
    this._shown = index;
    this._chosen = this._listed[index] ?? null;
    this._wanted = undefined;
  }

  private _indexIn(options: Option[]): number {
    if (this._wanted !== undefined) {
      const index = options.findIndex((option) => option.value === this._wanted);
      if (index < 0) return -1;
      this._chosen = options[index];
      this._wanted = undefined;
      return index;
    }
    if (this._chosen === null) return -1;
    if (this._chosen) {
      const index = options.indexOf(this._chosen);
      if (index >= 0) return index;
      this._chosen = undefined;
    }
    for (let i = options.length - 1; i >= 0; i--) if (options[i].defaultSelected) return i;
    return options.findIndex((option) => !option.disabled && !(option.parent as any)?.disabled);
  }

  private _chosenChanged() {
    if (!this._queued) this._show();
    syncStates(this);
  }

  /** Hands the native menu its entries: `d` for a disabled one, `g` for a group's title, `i` for one in a group. */
  private _push() {
    this._queued = false;
    const native = this[native_] as any;
    if (!native) return;
    const entries: string[] = [];
    const add = (option: Option, group?: OptGroup) => entries.push(`${group ? 'i' : ''}${option.disabled || group?.disabled ? 'd' : ''}${FIELD}${clean(option.label || option.text)}`);
    for (const child of this._viewChildren as any[]) {
      if (child instanceof Option) add(child);
      else if (child instanceof OptGroup) {
        entries.push(`g${FIELD}${clean(child.label)}`);
        for (const inner of child._viewChildren as any[]) if (inner instanceof Option) add(inner, child);
      }
    }
    this._listed = this.options;
    const text = entries.join(ENTRY);
    if (text !== this._entries) {
      this._entries = text;
      if (__ANDROID__) native.setOptions(text);
      else if (__APPLE__) native.options = text;
      else native.Options = text;
    }
    this._show();
  }

  private _show() {
    const native = this[native_] as any;
    if (!native) return;
    this._shown = this._indexIn(this._listed);
    if (__ANDROID__) native.setSelectedIndex(this._shown);
    else if (__APPLE__) native.selectedIndex = this._shown;
    else native.SelectedIndex = this._shown;
  }
}
defineControl(Select, 'select');
