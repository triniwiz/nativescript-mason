import { createRef, useRef } from 'react';
import type { Div, Input } from '@triniwiz/nativescript-masonkit';
import type { MasonProps, MasonStyle } from '@triniwiz/nativescript-masonkit/react/jsx';

const card: MasonStyle = { display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12, padding: '8px 12px', '--accent': '#38bdf8' };

function Card({ children, ...rest }: MasonProps<Div>) {
  return (
    <div className="card" style={card} {...rest}>
      {children}
    </div>
  );
}

export function Page() {
  const input = useRef<Input>(null);
  const root = createRef<Div>();
  return (
    <main ref={root as never} role="main" aria-label="Page" data-testid="page">
      <Card key="card" title="A card" tabIndex={0} onClick={(event) => event.currentTarget.getBoundingClientRect().top + event.target.id} />
      <form onSubmit={(event) => event.preventDefault()}>
        <label htmlFor="mail">Mail</label>
        <input
          id="mail"
          ref={input}
          type="email"
          required
          maxLength="40"
          onChange={(event) => event.value.trim()}
          onKeyDown={(event) => event.key === 'Enter' && input.current?.blur()}
        />
        <textarea rows={3} defaultValue="Hi" readOnly />
        <select onChange={(event) => event.currentTarget.selectedOptions.length}>
          <option value="a">A</option>
        </select>
        <button type="submit" disabled={false}>
          Send
        </button>
      </form>
      <a href="https://example.com">Link</a>
      <img src="~/cat.png" alt="A cat" width="50%" height={40} />
      <details onToggle={(event) => event.newState === 'open'}>
        <summary>More</summary>
      </details>
      <div onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)} onTransitionEnd={(event) => event.propertyName} />
      <scroll style={{ overflowY: 'scroll', position: 'sticky' }} onScroll={(event) => event.currentTarget.scrollTop} />
      <unorderedlist items={[1, 2]} />
    </main>
  );
}

export const mistakes = [
  // @ts-expect-error: not an input type
  <input type="emial" />,
  // @ts-expect-error: `required` belongs to controls
  <div required />,
  // @ts-expect-error: no such CSS property
  <div style={{ backgroundColour: 'red' }} />,
  // @ts-expect-error: a read-only property
  <div scrollHeight={3} />,
  // @ts-expect-error: a pointer event has no key
  <div onPointerDown={(event) => event.key} />,
];
