import { View, Text, Div, Span, Form, Input, Select, Option } from '@triniwiz/nativescript-masonkit';
import { Label } from '@nativescript/core';

// Mason and core children both type-check through the published entry point.
const root = new View();
const index: number = root.getChildIndex(new Text()) + root.getChildIndex(new Label());
void index;

const div = new Div();
const span = new Span();
span.textContent = 'hello';
div.addChild(span);

const input = new Input();
input.type = 'email';
input.required = true;
const missing: boolean = input.validity.valueMissing;
const select = new Select();
const option = new Option();
option.value = 'a';
select.addChild(option);
const chosen: string = select.value;
const form = new Form();
const entries: [string, string][] = form.entries();
input.click();
void [missing, chosen, entries];
