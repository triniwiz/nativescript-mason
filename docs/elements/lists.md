# Lists

`<ul>`, `<ol>` and `<li>` render lists with markers, as in a browser:

```html
<ul>
  <li>Milk</li>
  <li>Eggs</li>
</ul>

<ol>
  <li>Preheat the oven</li>
  <li>Mix the batter</li>
</ol>
```

- `<ul>` and `<ol>` are block containers with `margin: 16px 0` and `padding-left: 40px`. The padding is the gutter the markers draw in.
- `<li>` is a block-level [text element](/elements/text): it holds text and inline content directly.
- `<ul>` draws discs, `<ol>` draws `1.`, `2.`, `3.`, ... counting its `<li>` children in order.

Markers are drawn on iOS, Android, Windows, Linux and HarmonyOS, in the item's text colour and scaled to its font size.

## list-style-type

| Value | Marker |
| --- | --- |
| `disc` | filled circle (default for `<ul>`) |
| `circle` | hollow circle |
| `square` | filled square |
| `decimal` | `1.` `2.` `3.` (default for `<ol>`) |
| `decimal-leading-zero` | `01.` `02.` `03.` |
| `lower-alpha`, `lower-latin` | `a.` `b.` `c.` |
| `upper-alpha`, `upper-latin` | `A.` `B.` `C.` |
| `lower-roman` | `i.` `ii.` `iii.` |
| `upper-roman` | `I.` `II.` `III.` |
| `lower-greek` | `α.` `β.` `γ.` |
| `none` | no marker |

Other CSS values (`georgian`, a custom string, ...) are ignored and the previous type stays.

`list-style-type` is inherited, as in CSS. Set it on the list to style every item, or on one item to override it:

```css
.checklist { list-style-type: square; }
.checklist .done { list-style-type: none; }
```

A nested list sets its own type, so a `<ul>` inside an `<ol>` keeps its discs.

## list-style-position

`outside` (default) draws the marker in the list's left padding. `inside` draws it as the start of the item's first line of text, so it wraps with the content:

```css
.compact { padding-left: 0; list-style-position: inside; }
```

## The list-style shorthand

`list-style` sets type and position together, in any order. An image (`url(...)`) is accepted by the parser but not drawn.

```css
ul.plain { list-style: none; }
ol.steps { list-style: decimal inside; }
```

`list-style: none` (or a utility class like `list-none`) removes the markers. Remove the padding too if you no longer want the gutter:

```css
ul.menu { list-style: none; padding-left: 0; margin: 0; }
```

With [preflight](/elements/#preflight), `<ul>` and `<ol>` start with `list-style-type: none` and no margin or padding.

::: tip
`start`, `reversed` and `<li value>` are not supported: an `<ol>` always counts from 1.
:::

## Data-bound list

Besides the HTML list elements, the base package exports a native, templated list widget for long, data-driven lists. It is a separate element from `<ul>`/`<ol>`: in framework templates those tags are always the HTML elements, so this widget is only reached by importing it or through an XML namespace.

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:list="@triniwiz/nativescript-masonkit/list"
      xmlns:li="@triniwiz/nativescript-masonkit/li"
      xmlns:text="@triniwiz/nativescript-masonkit/text">
  <list:OrderedList items="{{ items }}" height="100%">
    <list:OrderedList.itemTemplate>
      <li:Li>
        <text:Text textContent="{{ name }}" />
      </li:Li>
    </list:OrderedList.itemTemplate>
  </list:OrderedList>
</Page>
```

`OrderedList` and `UnorderedList` (also exported from the package root under those names; the root `Ul`, `Ol` and `Li` are the HTML elements) take:

| Member | Meaning |
| --- | --- |
| `items` | An array, an `ObservableArray` (changes refresh the list) or an `ItemsSource`. |
| `itemTemplate` | Template for each item. |
| `itemTemplates`, `itemTemplateSelector` | Several keyed templates, and a function or binding expression that picks one per item. |
| `itemIdGenerator` | `(item, index, items) => number`; defaults to the index. |
| `refresh()` | Re-renders the items, reading the item count again (use it after changing a plain array in place). |
| `scrollToIndex(index)`, `scrollToIndexAnimated(index)` | Scrolls the item at `index` to the top of the list. In a list on Windows, Linux or HarmonyOS that has no height of its own, the scroll view around it scrolls. |
| `itemLoading` event | Fired as each item view is prepared. A handler may set `args.view` to supply the row. |
| `itemDisposed` event | Fired when the list drops a row's view (`args.view`) for good. |
| `loadMoreItems` event | Fired when the last item is shown. |

Rows are styled by the page's CSS like any other view. A row's root element is laid out as a block in the row: with no width set it fills the row, flex and grid included, and its margins count toward the row's height.

When sizing the list:

- Rows are recycled: only those in or near view exist. Give the list a height (`height: 100%` in a `GridLayout` star row, for example). Without one it measures 0 on iOS and Android and shows nothing. On Windows, Linux and HarmonyOS it is then as tall as all its rows and scrolls with the scroll view it is in, still creating only the rows near view.
- On Windows, Linux and HarmonyOS a list with `display: grid`, `display: flex` or a vertical `writing-mode` creates every row.
- It is a `ul`/`ol`, so it keeps the 40px `padding-left` gutter for markers. Set `padding: 0` if the rows have no markers.

### Vue

`@triniwiz/nativescript-masonkit/vue` exports `MasonList`, which turns slots into item templates (nativescript-vue 3.1.2 or later). Each slot receives `{ item, index, even, odd }`; `itemTemplateSelector(item, index, items)` returns the slot name for an item, and `default` is used otherwise. Add `ordered` for an `OrderedList`.

```vue
<script setup lang="ts">
import { ref } from 'nativescript-vue';
import { MasonList } from '@triniwiz/nativescript-masonkit/vue';

const list = ref();
const rows = ref([
  { type: 'day', label: 'Monday' },
  { type: 'vote', title: 'Lunch?' },
]);
</script>

<template>
  <MasonList ref="list" :items="rows" :itemTemplateSelector="(row) => row.type" style="height: 100%; padding: 0">
    <template #day="{ item }">
      <div class="day"><span>{{ item.label }}</span></div>
    </template>
    <template #vote="{ item, index }">
      <div class="card">{{ index }}. {{ item.title }}</div>
    </template>
  </MasonList>
</template>
```

The component ref has `scrollToIndex(index, animated?)`, `refresh()` and `nativeView`.
