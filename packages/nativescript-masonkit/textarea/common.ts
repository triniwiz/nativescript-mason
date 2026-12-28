import { Property } from '@nativescript/core';
import { InputBase } from '../input/common';
import { defineControl, syncStates } from '../forms';
import { textNode_ } from '../symbols';

const isText = (node: any) => node?.nodeType === 3;

export class TextAreaBase extends InputBase {
  private _nodes: any[] = [];

  _hasSelection(): boolean {
    return true;
  }

  // The text between the tags is the field's default value.
  insertBefore(child: any, reference: any) {
    if (!isText(child)) return super.insertBefore(child, reference);
    const at = reference == null ? -1 : this._nodes.indexOf(reference);
    this._nodes.splice(at < 0 ? this._nodes.length : at, 0, child);
    const sync = () => this._nodesChanged();
    child[textNode_] = {
      setData: sync,
      set data(_: string) {
        sync();
      },
      set Data(_: string) {
        sync();
      },
    };
    (this as any)._installTextNodeProxy(child);
    sync();
  }

  removeChild(child: any) {
    if (!isText(child)) return super.removeChild(child);
    const at = this._nodes.indexOf(child);
    if (at < 0) return;
    this._nodes.splice(at, 1);
    child[textNode_] = undefined;
    this._nodesChanged();
  }

  // @ts-ignore: an accessor over the base class's property
  get textContent(): string {
    return this.defaultValue;
  }

  set textContent(value: string) {
    this._nodes = [];
    this.defaultValue = value;
  }

  private _nodesChanged() {
    this.defaultValue = this._nodes.map((node) => node.data ?? node.text ?? '').join('');
  }
}
defineControl(TextAreaBase, 'textarea');

export const rowsProperty = new Property<TextAreaBase, number>({
  name: 'rows',
  defaultValue: 2,
  valueConverter: (v) => Number(v),
});
rowsProperty.register(TextAreaBase);

export const colsProperty = new Property<TextAreaBase, number>({
  name: 'cols',
  defaultValue: 20,
  valueConverter: (v) => Number(v),
});
colsProperty.register(TextAreaBase);

export const maxLengthProperty = new Property<TextAreaBase, number>({
  name: 'maxLength',
  defaultValue: -1,
  valueConverter: (v) => Number(v),
  valueChanged: (target) => syncStates(target),
});
maxLengthProperty.register(TextAreaBase);
Object.defineProperty(TextAreaBase.prototype, 'maxlength', Object.getOwnPropertyDescriptor(TextAreaBase.prototype, 'maxLength'));

export const nameProperty = new Property<TextAreaBase, string>({
  name: 'name',
  defaultValue: '',
});
nameProperty.register(TextAreaBase);
