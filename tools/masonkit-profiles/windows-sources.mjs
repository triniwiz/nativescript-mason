import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fullSourceRoot, workspaceRoot } from './sources.mjs';

const widgets = {
  inputs: ['Input', 'TextArea'],
  'rich-text': ['Text', 'TextNode', 'Br', 'TextAutomationPeer', 'InlineAutomationPeer'],
  images: ['Image'],
  buttons: ['Button'],
  lists: ['Li', 'List'],
  'web-elements': ['SummaryAutomationPeer'],
};

const nativeRoot = resolve(fullSourceRoot, 'src-native/windows');

export function windowsPackageTargets(features) {
  const file = resolve(fullSourceRoot, 'platforms/windows/plugin.targets');
  const excluded = new Set(Object.entries(widgets).flatMap(([feature, names]) => features.includes(feature) ? [] : names));
  const targets = readFileSync(file, 'utf8').split('\n').filter((line) => {
    const name = line.match(/<NSMasonActivatableClass Include="NativeScript\.Mason\.(\w+)"/)?.[1];
    return !excluded.has(name);
  }).join('\n');
  const managed = Object.values(widgets).flat().map((name) => 'NativeScript.Mason.' + name).join(';');
  // A framework can change profiles and rebuild using an existing app manifest.
  return replace(targets, '$chg=$false; foreach($id in $ids)', '$chg=$false; $managed=\'' + managed +
    '\'.Split(\';\'); foreach($c in @($srv.SelectNodes(\'a:ActivatableClass\',$m))){$id=$c.GetAttribute(\'ActivatableClassId\'); ' +
    'if(($managed -contains $id) -and ($ids -notcontains $id)){[void]$srv.RemoveChild($c);$chg=$true}}; foreach($id in $ids)');
}

function replace(text, before, after = '') {
  if (text.split(before).length !== 2) throw new Error('WinRT source boundary changed: ' + before.slice(0, 100));
  return text.replace(before, after);
}

function section(text, start, end) {
  const first = text.indexOf(start);
  const last = text.indexOf(end, first + start.length);
  if (first < 0 || last <= first) throw new Error('WinRT source section changed: ' + start);
  return text.slice(first, last);
}

export function stageWindowsSources(features) {
  const enabled = new Set(features);
  const profile = ['layout', ...features].join('-');
  const stage = resolve(workspaceRoot, 'tmp/masonkit-windows-profiles', profile, 'windows');
  mkdirSync(stage, { recursive: true });
  const component = resolve(stage, 'Mason');
  rmSync(component, { force: true, recursive: true });
  cpSync(resolve(nativeRoot, 'Mason'), component, {
    recursive: true,
    filter: (filename) => !/[/\\](?:bin|obj|x64|ARM64|Generated Files)$/.test(filename),
  });
  const read = (name) => readFileSync(resolve(component, name), 'utf8').replaceAll('\r\n', '\n');
  const write = (name, text) => writeFileSync(resolve(component, name), text);
  const edit = (name, transform) => write(name, transform(read(name)));
  const excluded = new Set(Object.entries(widgets).flatMap(([feature, names]) => enabled.has(feature) ? [] : names));
  edit('NativeScript.Mason.vcxproj', (text) => text.split('\n').filter((line) => {
    const name = line.match(/<\w+ Include="(\w+)\.(?:cpp|h|idl)" \/>/)?.[1];
    return !excluded.has(name);
  }).join('\n'));
  for (const name of excluded) for (const extension of ['cpp', 'h', 'idl']) {
    rmSync(resolve(component, name + '.' + extension), { force: true });
  }

  const factories = new Set([
    ...(!enabled.has('rich-text') ? ['CreateTextNode', 'CreateLineBreakNode'] : []),
    ...(!enabled.has('images') ? ['CreateImageNode'] : []),
    ...(!enabled.has('buttons') ? ['CreateButtonNode'] : []),
    ...(!enabled.has('lists') && !enabled.has('web-elements') ? ['CreateListItemNode'] : []),
  ]);
  for (const name of ['Mason.h', 'Mason.idl', 'View.cpp']) {
    edit(name, (text) => text.split('\n').filter((line) => !factories.has(line.match(/\b(Create\w+Node)\(/)?.[1])).join('\n'));
  }
  edit('Mason.cpp', (text) => text.replace(/^    nsm::Node Mason::(Create\w+Node)\([^\n]*\n    \{[\s\S]*?^    \}\n\n/gm, (body, name) => factories.has(name) ? '' : body));

  if (!enabled.has('lists')) edit('Positioning.h', (text) => replace(text, ' || root.try_as<nsm::Li>() || root.try_as<nsm::List>()'));
  if (!enabled.has('web-elements')) {
    edit('View.cpp', (text) => {
      text = replace(text, '#include "Text.h"\n#include "SummaryAutomationPeer.h"\n');
      text = replace(text, "        // Children added to a closed details since the last pass are hidden before they're synced.\n        if (m_role == 1) HideClosedContent(false);\n");
      return replace(text, section(text, '    // ---- <details> / <summary>', '\n}'));
    });
    edit('View.h', (text) => text.replace(/        int32_t Role\(\) const noexcept[\s\S]*?OnCreateAutomationPeer\(\);\n/, '')
      .replace(/        int32_t m_role\{ 0 \};[\s\S]*?void RefreshSummary\(\);\n/, ''));
    edit('View.idl', (text) => replace(text, section(text, '        // HTML <details>', '\n    }')));
    if (enabled.has('rich-text')) edit('Text.cpp', (text) => {
      const method = section(text, '    std::wstring Text::SummaryMarker()', '    std::wstring Text::InsideMarker()');
      return replace(text, method, '    std::wstring Text::SummaryMarker() const { return {}; }\n\n');
    });
  }
  if (!enabled.has('rich-text')) {
    edit('PanelCore.h', (text) => replace(replace(text, '#include "TextAtlas.h"\n'), '            mason_atlas::Flush();\n'));
    edit('Events.cpp', (text) => {
      text = replace(text, '#include "Text.h"\n');
      text = replace(text, section(text, '        if (auto text = element.try_as<nsm::Text>())', '        auto object = element.try_as'));
      // For the two event-origin searches, retain the path for ordinary Mason elements.
      text = text.replace(/            if \(auto text = cur\.try_as<nsm::Text>\(\)\)\n            \{[^]*?\n            \}\n            else if \(cur\.try_as<nsm::IMasonElement>\(\)\)/g,
        '            if (cur.try_as<nsm::IMasonElement>())');
      text = replace(text, section(text, '            const bool text = hit.try_as<nsm::Text>()', '            // pointer-events: none'),
        '            if (!hit.try_as<nsm::IMasonElement>() || ClippedOut(hit, point)) continue;\n');
      text = replace(text, ' || cur.try_as<nsm::Text>()');
      text = replace(text, 'child.try_as<nsm::IMasonElement>() || child.try_as<nsm::Text>()',
        'static_cast<bool>(child.try_as<nsm::IMasonElement>())');
      text = replace(text, '(entry && (entry->hooked || entry->pointerHooked)) || element.try_as<nsm::Text>()', 'entry && (entry->hooked || entry->pointerHooked)');
      if (text.includes('nsm::Text')) throw new Error('WinRT events still reference the rich-text class.');
      return text;
    });
    if (enabled.has('inputs')) {
      const text = readFileSync(resolve(nativeRoot, 'Mason/Text.cpp'), 'utf8').replaceAll('\r\n', '\n');
      const helpers = section(text, '    std::wstring ToLower(', '    // Every live Text');
      let faces = section(text, '    std::vector<std::pair<std::wstring, std::wstring>> const& LoadedFaces()', '    // The faces texts were last resolved against.');
      faces = replace(faces, '    std::vector<std::pair<std::wstring, std::wstring>> const& LoadedFaces()', '    inline std::vector<std::pair<std::wstring, std::wstring>> LoadedFaces()');
      faces = replace(faces, section(faces, '        struct Cache', '        try'), '        std::vector<std::pair<std::wstring, std::wstring>> faces;\n');
      faces = replace(faces, section(faces, '            const uint32_t size', '            for (auto const& face'), '            if (!set) return faces;\n').replaceAll('cache->faces', 'faces');
      const resolveFamily = replace(section(text, '    bool IsGenericFamily(', '    // UISettings.TextScaleFactor'), '        WatchFontLoads();\n');
      write('ProfileFontFamily.h', '#pragma once\n#include "DWriteText.h"\n#include <winrt/NativeScript.FontManager.h>\n\nnamespace mason_profile {\n' +
        helpers.replaceAll('    std::wstring ', '    inline std::wstring ').replaceAll('        inline std::wstring ', '        std::wstring ') +
        faces + resolveFamily.replace('    bool IsGenericFamily', '    inline bool IsGenericFamily').replace('    std::wstring ResolveFamily', '    inline std::wstring ResolveFamily') + '\n}\n');
      for (const name of ['Input.cpp', 'TextArea.cpp']) {
        edit(name, (input) => replace(replace(input, '#include "Text.h"', '#include "ProfileFontFamily.h"'),
          'Text::ResolveFontFamily(families)', 'hstring{ mason_profile::ResolveFamily(std::wstring_view(families)) }'));
      }
    }
  }
  if (enabled.has('rich-text') && !enabled.has('buttons')) {
    edit('Text.idl', (text) => replace(text, '        static Text CreateButton();\n'));
    edit('Text.h', (text) => replace(replace(replace(text, '        struct ButtonTag {};\n\n'),
      '        explicit Text(ButtonTag);\n'), '        static winrt::NativeScript::Mason::Text CreateButton();\n'));
    edit('Text.cpp', (text) => replace(replace(text,
      section(text, '    Text::Text(ButtonTag)', '    void Text::RaiseInvoked()')),
      section(text, '    nsm::Text Text::CreateButton()', '    void Text::Init(')));
  }
  return { profile, component };
}
