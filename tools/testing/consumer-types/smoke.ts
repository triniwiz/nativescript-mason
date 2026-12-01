import { View, Text, Div, Span } from '@triniwiz/nativescript-masonkit';
import { Label } from '@nativescript/core';

// Mason and core children both type-check through the published entry point.
const root = new View();
const index: number = root.getChildIndex(new Text()) + root.getChildIndex(new Label());
void index;

const div = new Div();
const span = new Span();
span.textContent = 'hello';
div.addChild(span);
