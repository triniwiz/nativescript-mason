# Forms and inputs

`<input>`, `<textarea>`, `<select>` and `<button>` are native controls that lay out and style like their HTML counterparts.

```html
<form class="signup">
  <fieldset>
    <legend>Account</legend>
    <label for="email">Email</label>
    <input type="email" id="email" name="email" placeholder="you@example.com" required />
    <label for="password">Password</label>
    <input type="password" id="password" name="password" minlength="8" required />
  </fieldset>
  <label><input type="checkbox" name="terms" required /> I accept the terms</label>
  <button class="primary">Create account</button>
</form>
```

## Input types

`type` defaults to `text` and can change at runtime. Every HTML type is accepted on iOS, Android, Windows, Linux and HarmonyOS:

| Type | Renders as |
| --- | --- |
| `text`, `search` | Single-line text field. `search` shows the search key on the keyboard. |
| `email`, `url`, `tel`, `number` | Text field with the matching keyboard. On Windows, `number` is a number box (not on Xbox). |
| `password` | Masked text field. |
| `time`, `datetime-local`, `month`, `week` | Text field with a date/time keyboard on Android, a plain text field on iOS and Linux. On Windows, `time` is a time picker. On HarmonyOS all but `week` open a picker. |
| `date` | Native date picker. On Linux, a plain text field. |
| `checkbox`, `radio` | Native check box and radio button. |
| `range` | Native slider. |
| `color` | Colour well that opens the system colour picker, or a panel with colour sliders on HarmonyOS. |
| `file` | Button that opens the system file picker. `accept` (default `*/*`) filters types, `multiple` allows several files. |
| `button`, `submit`, `reset` | Push button; `value` is its label. |

Text-like inputs and buttons are `inline-block` and draw default field or button chrome (padding, border, radius) that your CSS overrides. They don't inherit the font size, weight or style around them, as in browsers: set those on the control itself. Buttons don't inherit the text color either, unless `View.preflight` is on. A disabled control fades its text, until your CSS gives the control a `color`.

## Properties

| Property | Meaning |
| --- | --- |
| `value` | Always a string, as on the web; setting `null` clears it. Setting the value the field already holds does nothing, so a framework that writes `value` back on every keystroke does not move the caret. |
| `defaultValue` | The initial value. It sets `value` until the user or code changes the field. |
| `placeholder` | Hint text. Colour it with `placeholder-color` (or a `::placeholder { color }` rule). |
| `checked` | Checkbox and radio state. |
| `name` | The name of the value in the [form's entries](#form). For radios it's also the group: checking one unchecks the others with the same `name` in the form. |
| `disabled` | Takes no input or focus, and is left out of the form. |
| `readonly` | The text can be selected and copied but not edited. For text fields, `date` and `<textarea>`. |
| `min`, `max`, `step` | Limits of `range`, `number` and the date and time types. A `range` slides between them (0 to 100 in steps of 1 by default) and `date` limits its picker (not on HarmonyOS); the others only [validate](#validation). |
| `minlength`, `maxlength` | Length of the text in UTF-16 units, as on the web. `maxlength` also stops typing and cuts what is pasted. |
| `required`, `pattern` | See [validation](#validation). |
| `autofocus` | Takes the focus when it's first shown. |
| `valueAsNumber`, `valueAsDate` | Numeric and date views of the value, for `range`, `number`, `date` and similar types. |
| `accept`, `multiple` | File inputs. |
| `selectionStart`, `selectionEnd`, `selectionDirection` | The [selection](#selection), or the caret when both ends are equal. |

Attributes with two words work under both names: `readonly` and `readOnly`, `maxlength` and `maxLength`.

`showPicker()` opens the picker of a `file`, `color` or `date` input or the menu of a `<select>` (on iOS, menus need 17.4). `click()` clicks any element from code: a check box toggles, a submit button submits.

## Selection

`text`, `search`, `url`, `tel` and `password` inputs and `<textarea>` have HTML's selection API. Offsets count UTF-16 units, as `value.length` does.

```ts
input.setSelectionRange(0, 3);
input.select(); // all of it
const { selectionStart, selectionEnd } = input;
input.setRangeText('new', selectionStart, selectionEnd, 'end');
```

The selection is kept while the field doesn't have the focus, and can be set before it's shown. On the other types `selectionStart` and `selectionEnd` are `null` and `setSelectionRange()` throws, as in browsers. `selectionDirection` is `none` for what the user selected.

On Windows a password field doesn't report what the user selected: the selection reads as what code set last, or the end of the text, and only the whole text can be shown selected.

## Styling checkboxes and radios

`:checked` matches a checked checkbox or radio, whether code or a tap changed it:

```css
.check:checked { background-color: #3d5afe; }
```

`appearance: none` removes the native control, so the element draws only its CSS box (background, border, radius) at its CSS size. Combined with `:checked`, that builds a fully custom control:

```css
.toggle {
  appearance: none;
  width: 20px;
  height: 20px;
  border: 2px solid #888;
  border-radius: 4px;
}
.toggle:checked { background-color: #3d5afe; border-color: #3d5afe; }
```

Any other `appearance` value keeps the native control.

## select

`<select>` opens the platform's menu: a pull-down on iOS, a drop-down on Android, a pop-up button on Mac, a combo box on Windows and a drop-down on Linux and HarmonyOS.

```html
<select name="size">
  <option value="s">Small</option>
  <option value="m" selected>Medium</option>
  <optgroup label="Special order">
    <option value="xl">Extra large</option>
    <option value="xxl" disabled>Sold out</option>
  </optgroup>
</select>
```

- `value` is the chosen option's `value`, or its text when it has none. `selectedIndex`, `selectedOptions`, `options` and `length` work as in the DOM.
- Without a `selected` option, the first one that isn't disabled is chosen. Set `selectedIndex` to `-1` for nothing.
- A value set before its option exists is chosen once the option is added, so the order a framework renders in doesn't matter.
- Choosing an option raises `input`, then `change`. Setting `value` from code raises neither.
- The control is as wide as its widest option unless CSS sizes it. `appearance: none` removes the arrow.
- `<select multiple>` isn't supported. Options only show text: styles and elements inside them are ignored.

## textarea

A multi-line field with `value`, `defaultValue`, `placeholder`, the [selection](#selection), `rows` (default 2) and `cols` (default 20), plus `name`, `disabled`, `readonly`, `required`, `minlength` and `maxlength` as above. `rows` and `cols` give its intrinsic size; CSS `width` and `height` override them.

```html
<textarea rows="4" placeholder="What happened?"></textarea>
<textarea>Text between the tags is the default value.</textarea>
```

## Events

| Event | When |
| --- | --- |
| `input` | The value changed: every keystroke, slider move, toggle, ... |
| `beforeinput` | Before an edit is applied (typing, paste, cut, a slider move). Call `preventDefault()` to reject it. |
| `compositionstart`, `compositionupdate`, `compositionend` | The keyboard composes text it hasn't committed yet: Japanese or Chinese input, an accent, a swiped or suggested word on some keyboards. |
| `change` | The user committed a change: toggled a checkbox, picked an option, date, colour or file, released a slider, or left a text field they had edited or pressed Enter in it. |
| `keydown` | Enter in a text field raises it with `key` `"Enter"` on every platform, also from an on-screen keyboard. |
| `invalid` | Validation found the control's value wrong. |
| `focus`, `blur` | A text field gained or lost focus. |
| `textChange` | Fired with every `input`, with `value` on the event, for code written against core's `TextField`. |

```ts
input.addEventListener('input', () => console.log(input.value));
checkbox.addEventListener('change', () => console.log(checkbox.checked));
```

## form

A click on a submit button, or Enter in a text field, checks the form's controls and raises `submit`. There is no page to load, so nothing happens after that: read the values in your listener.

```ts
form.addEventListener('submit', () => {
  const values = Object.fromEntries(form.entries());
  save(values);
});
```

- `<button>` submits unless its `type` is `button` or `reset`, as on the web. Call `preventDefault()` on its `click` to stop it.
- Enter clicks the first submit button. Without one, it submits a form that has a single text field.
- `requestSubmit()` does what a submit button does. `submitter` on the event is the button that was used.
- `entries()` lists the `[name, value]` pairs a browser would send: named controls that aren't disabled, and only checked check boxes and radios. Pass the submitter to include its own pair. File inputs give their label; read their files from the `change` event.
- `reset()`, or a `type="reset"` button, raises `reset` and puts back the values the controls started with.
- `form="id"` on a control outside the form makes it part of it. `elements` has all of them.
- `<fieldset disabled>` disables every control in it, except those in its `<legend>`. `<fieldset>` and `<legend>` have no default border or placement.

## label

A tap on a `<label>` focuses its text field, toggles its check box, checks its radio or opens its select. `for` names the control's `id`; without it, the label is for the first control inside it. Screen readers read the label as the control's name.

## Validation

Every control has `validity`, `validationMessage`, `willValidate`, `checkValidity()`, `reportValidity()` and `setCustomValidity(message)`, and a form has the check and report methods for all of its controls. They follow HTML's rules for `required`, `pattern`, `minlength`, `maxlength`, `min`, `max`, `step` and the `email` and `url` types.

A submit with an invalid control raises `invalid` on it, focuses the first one and stops. No message pops up: show `validationMessage` yourself.

```ts
email.addEventListener('invalid', () => (hint.textContent = email.validationMessage));
```

`novalidate` on the form, or `formnovalidate` on the button, submits without checking.

Style controls by their state with `:invalid`, `:valid`, `:user-invalid`, `:user-valid`, `:required`, `:optional`, `:read-only`, `:read-write` and `:placeholder-shown`:

```css
input:user-invalid { border-color: #d32f2f; }
```

`:user-invalid` matches once the user has left the field or tried to submit, so an empty form doesn't start out red.
