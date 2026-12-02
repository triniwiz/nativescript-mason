#pragma once
// SVG documents parsed by mason-core (svg-buffer.schema) and drawn with Direct2D, as Background.kt draws them.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <limits>
#include <memory>
#include <string>
#include <string_view>
#include <vector>
#include <d2d1_3.h>
#include <d2d1effects.h>
#include <wincodec.h>
#include <winrt/Windows.Security.Cryptography.h>
#include "DWriteText.h"
#include "SvgBuffer.h"
#include "include/mason_native.h"

namespace mason_svgdraw
{
    /// Affine [a, b, c, d, e, f]: x' = a x + c y + e, y' = b x + d y + f.
    using Affine = std::array<float, 6>;

    inline constexpr float kPathMove = 0.0f, kPathLine = 1.0f, kPathCubic = 2.0f, kPathQuad = 3.0f, kPathClose = 4.0f;
    /// Largest pattern tile edge, in device px.
    inline constexpr uint32_t kMaxPatternTile = 2048;
    /// Text outlines are taken at this size and scaled, so tiny viewBox units keep their shape.
    inline constexpr float kShapeSize = 100.0f;

    struct Op;

    struct Stop
    {
        float offset{ 0.0f };
        uint32_t argb{ 0 };
        bool currentColor{ false };
    };

    struct Gradient
    {
        bool radial{ false };
        float x1{}, y1{}, x2{}, y2{}, cx{}, cy{}, r{}, fx{}, fy{};
        uint8_t spread{ mason_svg_buffer::spread::kPad };
        Affine transform{};
        std::vector<Stop> stops;
    };

    struct Pattern
    {
        float width{}, height{};
        Affine transform{};
        std::vector<Op> ops;
    };

    struct Paint
    {
        uint8_t kind{ mason_svg_buffer::paint::kNone };
        uint32_t argb{ 0 };
        std::shared_ptr<Gradient> gradient;
        std::shared_ptr<Pattern> pattern;
    };

    struct ClipPath
    {
        std::vector<float> commands;
        Affine transform{};
        bool evenOdd{ false };
    };

    struct Clip
    {
        std::vector<ClipPath> paths;
    };

    struct Raster
    {
        std::vector<uint8_t> pixels;
        uint32_t width{ 0 }, height{ 0 };
    };

    struct Image
    {
        std::string href;
        float x{}, y{}, width{ NAN }, height{ NAN };
        int8_t alignX{ 0 }, alignY{ 0 };
        bool slice{ false };
        Affine transform{};
        float opacity{ 1.0f };
        /// Decoded on first draw; empty when the href isn't a base64 raster.
        mutable std::shared_ptr<Raster> raster;
        mutable bool decoded{ false };
    };

    struct Shape
    {
        std::vector<float> commands;
        Affine transform{};
        Paint fill;
        float fillOpacity{ 1.0f };
        bool evenOdd{ false };
        Paint stroke;
        float strokeOpacity{ 1.0f }, strokeWidth{ 1.0f };
        uint8_t cap{ mason_svg_buffer::cap::kButt }, join{ mason_svg_buffer::join::kMiter };
        float miterLimit{ 4.0f };
        std::vector<float> dashes;
        float dashOffset{ 0.0f };
    };

    struct Mask
    {
        std::vector<Op> ops;
        Clip region;
        bool luminance{ true };
    };

    struct Op
    {
        uint8_t kind{ mason_svg_buffer::op::kEndGroup };
        float opacity{ 1.0f };
        std::shared_ptr<Shape> shape;
        std::shared_ptr<Clip> clip;
        std::shared_ptr<Image> image;
        std::shared_ptr<Mask> mask;
        std::vector<Op> content;
    };

    struct Document
    {
        /// Intrinsic size in CSS px.
        float width{}, height{};
        bool hasViewBox{ false };
        float viewBox[4]{};
        int8_t alignX{ 0 }, alignY{ 0 };
        bool slice{ false };
        bool usesCurrentColor{ false };
        std::vector<Op> ops;

        /// The affine that maps root user space onto an outW x outH viewport.
        Affine ViewportTransform(float outW, float outH) const
        {
            if (!hasViewBox) return { outW / width, 0.0f, 0.0f, outH / height, 0.0f, 0.0f };
            const float sx = outW / viewBox[2], sy = outH / viewBox[3];
            if (alignX == mason_svg_buffer::align::kNone || alignY == mason_svg_buffer::align::kNone)
                return { sx, 0.0f, 0.0f, sy, -viewBox[0] * sx, -viewBox[1] * sy };
            const float s = slice ? (std::max)(sx, sy) : (std::min)(sx, sy);
            return { s, 0.0f, 0.0f, s, -viewBox[0] * s + (outW - viewBox[2] * s) * (alignX + 1) / 2.0f,
                -viewBox[1] * s + (outH - viewBox[3] * s) * (alignY + 1) / 2.0f };
        }
    };

    // ---- Decoding ----

    class Reader
    {
    public:
        Reader(uint8_t const* data, size_t size) : m_data(data), m_size(size), m_at(mason_svg_buffer::header::kStride) {}

        std::shared_ptr<Document> Read()
        {
            namespace h = mason_svg_buffer::header;
            if (m_size < h::kStride) return nullptr;
            auto doc = std::make_shared<Document>();
            doc->width = F32(h::kWidth);
            doc->height = F32(h::kHeight);
            doc->hasViewBox = m_data[h::kHasViewbox] != 0;
            doc->viewBox[0] = F32(h::kViewboxX);
            doc->viewBox[1] = F32(h::kViewboxY);
            doc->viewBox[2] = F32(h::kViewboxWidth);
            doc->viewBox[3] = F32(h::kViewboxHeight);
            doc->alignX = static_cast<int8_t>(m_data[h::kAlignX]);
            doc->alignY = static_cast<int8_t>(m_data[h::kAlignY]);
            doc->slice = m_data[h::kSlice] != 0;
            doc->usesCurrentColor = m_data[h::kUsesCurrentColor] != 0;
            doc->ops = Ops();
            return m_ok ? doc : nullptr;
        }

    private:
        uint8_t const* m_data;
        size_t m_size;
        size_t m_at;
        bool m_ok{ true };

        float F32(size_t at) const
        {
            float v;
            std::memcpy(&v, m_data + at, 4);
            return v;
        }

        bool Has(size_t n)
        {
            if (m_at + n <= m_size) return true;
            m_ok = false;
            m_at = m_size;
            return false;
        }

        uint8_t U8() { return Has(1) ? m_data[m_at++] : 0; }
        uint32_t U32()
        {
            if (!Has(4)) return 0;
            uint32_t v;
            std::memcpy(&v, m_data + m_at, 4);
            m_at += 4;
            return v;
        }
        float F32()
        {
            if (!Has(4)) return 0.0f;
            const float v = F32(m_at);
            m_at += 4;
            return v;
        }
        Affine Matrix()
        {
            Affine m;
            for (auto& v : m) v = F32();
            return m;
        }
        std::vector<float> Floats(uint32_t count)
        {
            std::vector<float> out;
            if (!Has(static_cast<size_t>(count) * 4)) return out;
            out.resize(count);
            std::memcpy(out.data(), m_data + m_at, static_cast<size_t>(count) * 4);
            m_at += static_cast<size_t>(count) * 4;
            return out;
        }
        std::vector<float> Path() { return Floats(U32()); }

        Clip ReadClip()
        {
            Clip clip;
            const uint32_t count = U32();
            for (uint32_t i = 0; i < count && m_ok; ++i)
            {
                ClipPath p;
                p.commands = Path();
                p.transform = Matrix();
                p.evenOdd = U8() != 0;
                clip.paths.push_back(std::move(p));
            }
            return clip;
        }

        Paint ReadPaint()
        {
            namespace pk = mason_svg_buffer::paint;
            Paint paint;
            paint.kind = U8();
            if (paint.kind == pk::kColor)
            {
                paint.argb = U32();
            }
            else if (paint.kind == pk::kGradient)
            {
                auto g = std::make_shared<Gradient>();
                g->radial = U8() != 0;
                g->x1 = F32(); g->y1 = F32(); g->x2 = F32(); g->y2 = F32();
                g->cx = F32(); g->cy = F32(); g->r = F32(); g->fx = F32(); g->fy = F32();
                g->spread = U8();
                g->transform = Matrix();
                const uint32_t stops = U32();
                for (uint32_t i = 0; i < stops && m_ok; ++i)
                {
                    Stop s;
                    s.offset = F32();
                    s.argb = U32();
                    s.currentColor = U8() != 0;
                    g->stops.push_back(s);
                }
                paint.gradient = std::move(g);
            }
            else if (paint.kind == pk::kPattern)
            {
                auto p = std::make_shared<Pattern>();
                p->width = F32();
                p->height = F32();
                p->transform = Matrix();
                p->ops = Ops();
                paint.pattern = std::move(p);
            }
            return paint;
        }

        std::vector<Op> Ops()
        {
            namespace ok = mason_svg_buffer::op;
            std::vector<Op> ops;
            const uint32_t count = U32();
            for (uint32_t i = 0; i < count && m_ok; ++i)
            {
                Op op;
                op.kind = U8();
                switch (op.kind)
                {
                case ok::kShape:
                {
                    auto s = std::make_shared<Shape>();
                    s->commands = Path();
                    s->transform = Matrix();
                    s->fill = ReadPaint();
                    s->fillOpacity = F32();
                    s->evenOdd = U8() != 0;
                    s->stroke = ReadPaint();
                    s->strokeOpacity = F32();
                    s->strokeWidth = F32();
                    s->cap = U8();
                    s->join = U8();
                    s->miterLimit = F32();
                    s->dashes = Floats(U32());
                    s->dashOffset = F32();
                    op.shape = std::move(s);
                    break;
                }
                case ok::kBeginGroup: op.opacity = F32(); break;
                case ok::kBeginClip: op.clip = std::make_shared<Clip>(ReadClip()); break;
                case ok::kImage:
                {
                    auto img = std::make_shared<Image>();
                    const uint32_t len = U32();
                    if (Has(len))
                    {
                        img->href.assign(reinterpret_cast<char const*>(m_data + m_at), len);
                        m_at += len;
                    }
                    img->x = F32(); img->y = F32(); img->width = F32(); img->height = F32();
                    img->alignX = static_cast<int8_t>(U8());
                    img->alignY = static_cast<int8_t>(U8());
                    img->slice = U8() != 0;
                    img->transform = Matrix();
                    img->opacity = F32();
                    op.image = std::move(img);
                    break;
                }
                case ok::kMasked:
                {
                    auto m = std::make_shared<Mask>();
                    m->ops = Ops();
                    m->region = ReadClip();
                    m->luminance = U8() != 0;
                    op.mask = std::move(m);
                    op.content = Ops();
                    break;
                }
                case ok::kEndGroup:
                case ok::kEndClip:
                    break;
                default:
                    m_ok = false;
                    break;
                }
                ops.push_back(std::move(op));
            }
            return ops;
        }
    };

    // ---- Text shaping for mason-core ----

    // Collects a glyph run's outline as css::path floats, at an origin and scale.
    struct OutlineSink : winrt::implements<OutlineSink, ID2D1SimplifiedGeometrySink>
    {
        std::vector<float>* out{ nullptr };
        float ox{ 0.0f }, oy{ 0.0f }, k{ 1.0f };

        void __stdcall SetFillMode(D2D1_FILL_MODE) noexcept override {}
        void __stdcall SetSegmentFlags(D2D1_PATH_SEGMENT) noexcept override {}
        void __stdcall BeginFigure(D2D1_POINT_2F p, D2D1_FIGURE_BEGIN) noexcept override
        {
            out->insert(out->end(), { kPathMove, (ox + p.x) * k, (oy + p.y) * k });
        }
        void __stdcall AddLines(D2D1_POINT_2F const* points, UINT32 count) noexcept override
        {
            for (UINT32 i = 0; i < count; ++i) out->insert(out->end(), { kPathLine, (ox + points[i].x) * k, (oy + points[i].y) * k });
        }
        void __stdcall AddBeziers(D2D1_BEZIER_SEGMENT const* beziers, UINT32 count) noexcept override
        {
            for (UINT32 i = 0; i < count; ++i)
            {
                auto const& b = beziers[i];
                out->insert(out->end(), { kPathCubic, (ox + b.point1.x) * k, (oy + b.point1.y) * k, (ox + b.point2.x) * k, (oy + b.point2.y) * k,
                    (ox + b.point3.x) * k, (oy + b.point3.y) * k });
            }
        }
        void __stdcall EndFigure(D2D1_FIGURE_END end) noexcept override
        {
            if (end == D2D1_FIGURE_END_CLOSED) out->push_back(kPathClose);
        }
        HRESULT __stdcall Close() noexcept override { return S_OK; }
    };

    // A text renderer that outlines each glyph run, the baseline at y 0.
    struct RunOutliner : winrt::implements<RunOutliner, IDWriteTextRenderer>
    {
        std::vector<float> floats;
        float baseline{ 0.0f }, k{ 1.0f };

        HRESULT __stdcall IsPixelSnappingDisabled(void*, BOOL* disabled) noexcept override
        {
            *disabled = TRUE;
            return S_OK;
        }
        HRESULT __stdcall GetCurrentTransform(void*, DWRITE_MATRIX* transform) noexcept override
        {
            *transform = DWRITE_MATRIX{ 1.0f, 0.0f, 0.0f, 1.0f, 0.0f, 0.0f };
            return S_OK;
        }
        HRESULT __stdcall GetPixelsPerDip(void*, FLOAT* pixelsPerDip) noexcept override
        {
            *pixelsPerDip = 1.0f;
            return S_OK;
        }
        HRESULT __stdcall DrawGlyphRun(void*, FLOAT x, FLOAT y, DWRITE_MEASURING_MODE, DWRITE_GLYPH_RUN const* run,
            DWRITE_GLYPH_RUN_DESCRIPTION const*, ::IUnknown*) noexcept override
        {
            if (!run || !run->fontFace || run->glyphCount == 0) return S_OK;
            auto sink = winrt::make_self<OutlineSink>();
            sink->out = &floats;
            sink->ox = x;
            sink->oy = y - baseline;
            sink->k = k;
            run->fontFace->GetGlyphRunOutline(run->fontEmSize, run->glyphIndices, run->glyphAdvances, run->glyphOffsets, run->glyphCount,
                run->isSideways, run->bidiLevel % 2, sink.get());
            return S_OK;
        }
        HRESULT __stdcall DrawUnderline(void*, FLOAT, FLOAT, DWRITE_UNDERLINE const*, ::IUnknown*) noexcept override { return S_OK; }
        HRESULT __stdcall DrawStrikethrough(void*, FLOAT, FLOAT, DWRITE_STRIKETHROUGH const*, ::IUnknown*) noexcept override { return S_OK; }
        HRESULT __stdcall DrawInlineObject(void*, FLOAT, FLOAT, IDWriteInlineObject*, BOOL, BOOL, ::IUnknown*) noexcept override { return S_OK; }
    };

    // The first family in the list the system has, generic names mapped as Chrome does.
    inline std::wstring ResolveFamily(std::wstring_view list)
    {
        std::vector<std::wstring> families;
        size_t start = 0;
        while (start <= list.size())
        {
            const size_t end = (std::min)(list.find(L'\x1F', start), list.size());
            if (end > start) families.emplace_back(list.substr(start, end - start));
            start = end + 1;
        }
        families.emplace_back(L"serif");
        for (auto const& f : families)
        {
            std::wstring lower = f;
            for (auto& ch : lower) ch = static_cast<wchar_t>(std::towlower(ch));
            if (lower == L"serif" || lower == L"ui-serif") return L"Times New Roman";
            if (lower == L"sans-serif" || lower == L"ui-sans-serif" || lower == L"ui-rounded") return L"Arial";
            if (lower == L"system-ui" || lower == L"-apple-system") return L"Segoe UI";
            if (lower == L"monospace" || lower == L"ui-monospace") return L"Consolas";
            if (lower == L"cursive") return L"Comic Sans MS";
            if (lower == L"fantasy") return L"Impact";
            if (mason_dwrite::SystemHasFamily(f)) return f;
        }
        return L"Times New Roman";
    }

    /// Reports one shaped run to mason-core: metrics, then the outline at the given size.
    inline void ShapeRun(std::wstring const& text, std::wstring const& family, int weight, bool italic, float size, float letterSpacing,
        float wordSpacing, CSvgShapeResult* out)
    {
        auto* factory = mason_dwrite::Factory();
        if (!factory || size <= 0.0f || text.empty()) return;
        const float k = size / kShapeSize;
        const auto style = italic ? DWRITE_FONT_STYLE_ITALIC : DWRITE_FONT_STYLE_NORMAL;
        const auto w = static_cast<DWRITE_FONT_WEIGHT>((std::clamp)(weight, 1, 999));
        winrt::com_ptr<IDWriteTextFormat> format;
        if (FAILED(factory->CreateTextFormat(family.c_str(), nullptr, w, style, DWRITE_FONT_STRETCH_NORMAL, kShapeSize, L"en-us", format.put()))) return;
        format->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        winrt::com_ptr<IDWriteTextLayout> layout;
        if (FAILED(factory->CreateTextLayout(text.c_str(), static_cast<UINT32>(text.size()), format.get(), mason_dwrite::kUnbounded,
                mason_dwrite::kUnbounded, layout.put())))
            return;
        if (letterSpacing != 0.0f || wordSpacing != 0.0f)
        {
            if (auto spaced = layout.try_as<IDWriteTextLayout1>())
            {
                if (letterSpacing != 0.0f) spaced->SetCharacterSpacing(0.0f, letterSpacing / k, 0.0f, { 0, static_cast<UINT32>(text.size()) });
                if (wordSpacing != 0.0f)
                {
                    for (UINT32 i = 0; i < text.size(); ++i)
                    {
                        if (text[i] == L' ' || text[i] == 0xA0) spaced->SetCharacterSpacing(0.0f, (letterSpacing + wordSpacing) / k, 0.0f, { i, 1 });
                    }
                }
            }
        }
        DWRITE_LINE_METRICS line{};
        UINT32 lines = 0;
        layout->GetLineMetrics(&line, 1, &lines);
        DWRITE_TEXT_METRICS metrics{};
        layout->GetMetrics(&metrics);
        auto outliner = winrt::make_self<RunOutliner>();
        outliner->baseline = line.baseline;
        outliner->k = k;
        layout->Draw(nullptr, outliner.get(), 0.0f, 0.0f);
        float ascent = 0.9f * size, descent = 0.25f * size, xHeight = 0.5f * size;
        winrt::com_ptr<IDWriteFontFamily> fontFamily = mason_dwrite::FamilyOf(mason_dwrite::Font{ nullptr, family });
        winrt::com_ptr<IDWriteFont> font;
        if (fontFamily && SUCCEEDED(fontFamily->GetFirstMatchingFont(w, DWRITE_FONT_STRETCH_NORMAL, style, font.put())))
        {
            DWRITE_FONT_METRICS m{};
            font->GetMetrics(&m);
            if (m.designUnitsPerEm > 0)
            {
                ascent = static_cast<float>(m.ascent) / m.designUnitsPerEm * size;
                descent = static_cast<float>(m.descent) / m.designUnitsPerEm * size;
                xHeight = static_cast<float>(m.xHeight) / m.designUnitsPerEm * size;
            }
        }
        mason_svg_shape_result(out, metrics.widthIncludingTrailingWhitespace * k, ascent, descent, xHeight, outliner->floats.data(),
            outliner->floats.size());
    }

    inline std::wstring Widen(char const* utf8)
    {
        const int len = static_cast<int>(std::strlen(utf8));
        if (len == 0) return {};
        std::wstring out(static_cast<size_t>(MultiByteToWideChar(CP_UTF8, 0, utf8, len, nullptr, 0)), L'\0');
        MultiByteToWideChar(CP_UTF8, 0, utf8, len, out.data(), static_cast<int>(out.size()));
        return out;
    }

    inline void ShapeCallback(void*, char const* text, char const* families, float size, int32_t weight, bool italic, float letterSpacing,
        float wordSpacing, CSvgShapeResult* out)
    {
        if (!text || !families) return;
        ShapeRun(Widen(text), ResolveFamily(Widen(families)), weight, italic, size, letterSpacing, wordSpacing, out);
    }

    /// Parses SVG text with mason-core; null when it isn't a usable SVG document.
    inline std::shared_ptr<Document> Parse(std::string const& svg)
    {
        CMasonBuffer* buffer = mason_svg_parse(svg.c_str(), &ShapeCallback, nullptr);
        if (!buffer) return nullptr;
        std::shared_ptr<Document> doc = buffer->data ? Reader(buffer->data, buffer->size).Read() : nullptr;
        mason_svg_buffer_release(buffer);
        return doc;
    }

    // ---- Drawing ----

    inline D2D1_MATRIX_3X2_F ToMatrix(Affine const& m) { return D2D1::Matrix3x2F(m[0], m[1], m[2], m[3], m[4], m[5]); }

    inline D2D1_COLOR_F ToColor(uint32_t argb, float opacity = 1.0f)
    {
        return D2D1::ColorF(((argb >> 16) & 0xFF) / 255.0f, ((argb >> 8) & 0xFF) / 255.0f, (argb & 0xFF) / 255.0f,
            ((argb >> 24) & 0xFF) / 255.0f * (std::clamp)(opacity, 0.0f, 1.0f));
    }

    inline winrt::com_ptr<ID2D1PathGeometry> PathGeometry(ID2D1Factory* factory, std::vector<float> const& c, bool evenOdd)
    {
        winrt::com_ptr<ID2D1PathGeometry> geometry;
        winrt::com_ptr<ID2D1GeometrySink> sink;
        if (FAILED(factory->CreatePathGeometry(geometry.put())) || FAILED(geometry->Open(sink.put()))) return nullptr;
        sink->SetFillMode(evenOdd ? D2D1_FILL_MODE_ALTERNATE : D2D1_FILL_MODE_WINDING);
        bool open = false;
        size_t i = 0;
        while (i < c.size())
        {
            const float tag = c[i++];
            auto need = [&](size_t n) { return i + n <= c.size(); };
            if (tag == kPathMove && need(2))
            {
                if (open) sink->EndFigure(D2D1_FIGURE_END_OPEN);
                sink->BeginFigure({ c[i], c[i + 1] }, D2D1_FIGURE_BEGIN_FILLED);
                open = true;
                i += 2;
            }
            else if (tag == kPathLine && need(2))
            {
                if (open) sink->AddLine({ c[i], c[i + 1] });
                i += 2;
            }
            else if (tag == kPathCubic && need(6))
            {
                if (open) sink->AddBezier(D2D1::BezierSegment({ c[i], c[i + 1] }, { c[i + 2], c[i + 3] }, { c[i + 4], c[i + 5] }));
                i += 6;
            }
            else if (tag == kPathQuad && need(4))
            {
                if (open) sink->AddQuadraticBezier(D2D1::QuadraticBezierSegment({ c[i], c[i + 1] }, { c[i + 2], c[i + 3] }));
                i += 4;
            }
            else if (tag == kPathClose)
            {
                if (open) sink->EndFigure(D2D1_FIGURE_END_CLOSED);
                open = false;
            }
            else
            {
                break;
            }
        }
        if (open) sink->EndFigure(D2D1_FIGURE_END_OPEN);
        sink->Close();
        return geometry;
    }

    /// A clip region in the space its paths' transforms map to: the union of its paths.
    inline winrt::com_ptr<ID2D1Geometry> ClipGeometry(ID2D1Factory* factory, Clip const& clip)
    {
        std::vector<winrt::com_ptr<ID2D1Geometry>> parts;
        bool sameRule = true;
        for (auto const& p : clip.paths)
        {
            auto path = PathGeometry(factory, p.commands, p.evenOdd);
            winrt::com_ptr<ID2D1TransformedGeometry> moved;
            if (path && SUCCEEDED(factory->CreateTransformedGeometry(path.get(), ToMatrix(p.transform), moved.put()))) parts.push_back(moved);
            sameRule = sameRule && p.evenOdd == clip.paths.front().evenOdd;
        }
        if (parts.empty()) return PathGeometry(factory, {}, false);
        if (sameRule)
        {
            std::vector<ID2D1Geometry*> raw;
            for (auto& g : parts) raw.push_back(g.get());
            winrt::com_ptr<ID2D1GeometryGroup> group;
            const auto mode = clip.paths.front().evenOdd ? D2D1_FILL_MODE_ALTERNATE : D2D1_FILL_MODE_WINDING;
            if (FAILED(factory->CreateGeometryGroup(mode, raw.data(), static_cast<UINT32>(raw.size()), group.put()))) return nullptr;
            return group;
        }
        // Mixed clip-rules: union paths that each keep their own rule.
        winrt::com_ptr<ID2D1Geometry> acc = parts.front();
        for (size_t i = 1; i < parts.size(); ++i)
        {
            winrt::com_ptr<ID2D1PathGeometry> merged;
            winrt::com_ptr<ID2D1GeometrySink> sink;
            if (FAILED(factory->CreatePathGeometry(merged.put())) || FAILED(merged->Open(sink.put()))) break;
            acc->CombineWithGeometry(parts[i].get(), D2D1_COMBINE_MODE_UNION, nullptr, sink.get());
            sink->Close();
            acc = merged;
        }
        return acc;
    }

    inline std::shared_ptr<Raster> DecodeRaster(std::string const& href)
    {
        using namespace winrt::Windows::Security::Cryptography;
        const size_t comma = href.find(',');
        if (href.rfind("data:", 0) != 0 || comma == std::string::npos || href.substr(0, comma).find(";base64") == std::string::npos) return nullptr;
        try
        {
            winrt::com_array<uint8_t> bytes;
            CryptographicBuffer::CopyToByteArray(CryptographicBuffer::DecodeFromBase64String(winrt::to_hstring(href.substr(comma + 1))), bytes);
            auto factory = winrt::create_instance<IWICImagingFactory>(CLSID_WICImagingFactory);
            winrt::com_ptr<IWICStream> stream;
            winrt::com_ptr<IWICBitmapDecoder> decoder;
            winrt::com_ptr<IWICBitmapFrameDecode> frame;
            winrt::com_ptr<IWICFormatConverter> converter;
            if (FAILED(factory->CreateStream(stream.put())) || FAILED(stream->InitializeFromMemory(bytes.data(), bytes.size()))) return nullptr;
            if (FAILED(factory->CreateDecoderFromStream(stream.get(), nullptr, WICDecodeMetadataCacheOnLoad, decoder.put()))) return nullptr;
            if (FAILED(decoder->GetFrame(0, frame.put())) || FAILED(factory->CreateFormatConverter(converter.put()))) return nullptr;
            if (FAILED(converter->Initialize(frame.get(), GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, nullptr, 0.0, WICBitmapPaletteTypeCustom)))
                return nullptr;
            UINT w = 0, h = 0;
            if (FAILED(converter->GetSize(&w, &h)) || w == 0 || h == 0 || w > 8192 || h > 8192) return nullptr;
            auto raster = std::make_shared<Raster>();
            raster->pixels.resize(static_cast<size_t>(w) * h * 4);
            if (FAILED(converter->CopyPixels(nullptr, w * 4, static_cast<UINT>(raster->pixels.size()), raster->pixels.data()))) return nullptr;
            raster->width = w;
            raster->height = h;
            return raster;
        }
        catch (...)
        {
            return nullptr;
        }
    }

    class Renderer
    {
    public:
        Renderer(ID2D1DeviceContext* ctx, uint32_t currentColor) : m_ctx(ctx), m_current(currentColor) { ctx->GetFactory(m_factory.put()); }

        /// Draws `ops`, whose root user space the context's transform maps to the target.
        void Draw(std::vector<Op> const& ops)
        {
            D2D1_MATRIX_3X2_F root;
            m_ctx->GetTransform(&root);
            int layers = 0;
            for (auto const& op : ops)
            {
                namespace ok = mason_svg_buffer::op;
                switch (op.kind)
                {
                case ok::kShape:
                    if (op.shape) DrawShape(*op.shape, root);
                    break;
                case ok::kBeginGroup:
                    m_ctx->PushLayer(D2D1::LayerParameters1(D2D1::InfiniteRect(), nullptr, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1::IdentityMatrix(),
                                         (std::clamp)(op.opacity, 0.0f, 1.0f)),
                        nullptr);
                    ++layers;
                    break;
                case ok::kBeginClip:
                {
                    auto geometry = op.clip ? ClipGeometry(m_factory.get(), *op.clip) : nullptr;
                    m_ctx->PushLayer(D2D1::LayerParameters1(D2D1::InfiniteRect(), geometry.get(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE), nullptr);
                    ++layers;
                    break;
                }
                case ok::kEndGroup:
                case ok::kEndClip:
                    if (layers > 0)
                    {
                        m_ctx->PopLayer();
                        --layers;
                    }
                    break;
                case ok::kImage:
                    if (op.image) DrawImage(*op.image, root);
                    break;
                case ok::kMasked:
                    if (op.mask) DrawMasked(*op.mask, op.content, root);
                    break;
                default:
                    break;
                }
                m_ctx->SetTransform(root);
            }
            while (layers-- > 0) m_ctx->PopLayer();
        }

    private:
        ID2D1DeviceContext* m_ctx;
        winrt::com_ptr<ID2D1Factory> m_factory;
        uint32_t m_current;

        uint32_t StopColor(Stop const& s) const
        {
            if (!s.currentColor) return s.argb;
            const uint32_t alpha = ((m_current >> 24) & 0xFF) * ((s.argb >> 24) & 0xFF) / 255;
            return (alpha << 24) | (m_current & 0xFFFFFF);
        }

        winrt::com_ptr<ID2D1Brush> GradientBrush(Gradient const& g, float opacity)
        {
            if (g.stops.empty()) return nullptr;
            if (g.stops.size() == 1)
            {
                winrt::com_ptr<ID2D1SolidColorBrush> solid;
                m_ctx->CreateSolidColorBrush(ToColor(StopColor(g.stops[0]), opacity), solid.put());
                return solid;
            }
            std::vector<D2D1_GRADIENT_STOP> stops;
            for (auto const& s : g.stops) stops.push_back({ s.offset, ToColor(StopColor(s)) });
            namespace sp = mason_svg_buffer::spread;
            const auto extend = g.spread == sp::kReflect ? D2D1_EXTEND_MODE_MIRROR : g.spread == sp::kRepeat ? D2D1_EXTEND_MODE_WRAP : D2D1_EXTEND_MODE_CLAMP;
            winrt::com_ptr<ID2D1GradientStopCollection> collection;
            if (FAILED(m_ctx->CreateGradientStopCollection(stops.data(), static_cast<UINT32>(stops.size()), D2D1_GAMMA_2_2, extend, collection.put())))
                return nullptr;
            const auto props = D2D1::BrushProperties((std::clamp)(opacity, 0.0f, 1.0f), ToMatrix(g.transform));
            if (!g.radial)
            {
                winrt::com_ptr<ID2D1LinearGradientBrush> brush;
                m_ctx->CreateLinearGradientBrush(D2D1::LinearGradientBrushProperties({ g.x1, g.y1 }, { g.x2, g.y2 }), props, collection.get(), brush.put());
                return brush;
            }
            winrt::com_ptr<ID2D1RadialGradientBrush> brush;
            m_ctx->CreateRadialGradientBrush(D2D1::RadialGradientBrushProperties({ g.cx, g.cy }, { g.fx - g.cx, g.fy - g.cy }, g.r, g.r), props,
                collection.get(), brush.put());
            return brush;
        }

        /// A wrapping brush for `pattern`, its tile rasterized at the scale it lands at under `transform`.
        winrt::com_ptr<ID2D1Brush> PatternBrush(Pattern const& pattern, D2D1_MATRIX_3X2_F const& transform, float opacity)
        {
            if (pattern.width <= 0.0f || pattern.height <= 0.0f) return nullptr;
            const D2D1_MATRIX_3X2_F m = ToMatrix(pattern.transform) * transform;
            const auto edge = [](float v) { return static_cast<uint32_t>((std::clamp)(std::ceil(v), 1.0f, static_cast<float>(kMaxPatternTile))); };
            const uint32_t pw = edge(pattern.width * std::hypot(m._11, m._12));
            const uint32_t ph = edge(pattern.height * std::hypot(m._21, m._22));
            winrt::com_ptr<ID2D1BitmapRenderTarget> rt;
            if (FAILED(m_ctx->CreateCompatibleRenderTarget(D2D1::SizeF(static_cast<float>(pw), static_cast<float>(ph)), D2D1::SizeU(pw, ph), rt.put())))
                return nullptr;
            auto tileCtx = rt.try_as<ID2D1DeviceContext>();
            if (!tileCtx) return nullptr;
            rt->BeginDraw();
            rt->Clear(D2D1::ColorF(0, 0, 0, 0));
            rt->SetTransform(D2D1::Matrix3x2F::Scale(pw / pattern.width, ph / pattern.height));
            rt->PushAxisAlignedClip(D2D1::RectF(0.0f, 0.0f, pattern.width, pattern.height), D2D1_ANTIALIAS_MODE_ALIASED);
            Renderer(tileCtx.get(), m_current).Draw(pattern.ops);
            rt->PopAxisAlignedClip();
            if (FAILED(rt->EndDraw())) return nullptr;
            winrt::com_ptr<ID2D1Bitmap> tile;
            if (FAILED(rt->GetBitmap(tile.put()))) return nullptr;
            winrt::com_ptr<ID2D1BitmapBrush> brush;
            const auto props = D2D1::BrushProperties((std::clamp)(opacity, 0.0f, 1.0f),
                D2D1::Matrix3x2F::Scale(pattern.width / pw, pattern.height / ph) * ToMatrix(pattern.transform));
            m_ctx->CreateBitmapBrush(tile.get(), D2D1::BitmapBrushProperties(D2D1_EXTEND_MODE_WRAP, D2D1_EXTEND_MODE_WRAP, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR),
                props, brush.put());
            return brush;
        }

        winrt::com_ptr<ID2D1Brush> PaintBrush(Paint const& paint, float opacity, D2D1_MATRIX_3X2_F const& transform)
        {
            namespace pk = mason_svg_buffer::paint;
            switch (paint.kind)
            {
            case pk::kColor:
            case pk::kCurrentColor:
            {
                winrt::com_ptr<ID2D1SolidColorBrush> brush;
                m_ctx->CreateSolidColorBrush(ToColor(paint.kind == pk::kColor ? paint.argb : m_current, opacity), brush.put());
                return brush;
            }
            case pk::kGradient: return paint.gradient ? GradientBrush(*paint.gradient, opacity) : nullptr;
            case pk::kPattern: return paint.pattern ? PatternBrush(*paint.pattern, transform, opacity) : nullptr;
            default: return nullptr;
            }
        }

        void DrawShape(Shape const& s, D2D1_MATRIX_3X2_F const& root)
        {
            namespace pk = mason_svg_buffer::paint;
            const bool fill = s.fill.kind != pk::kNone && s.fillOpacity > 0.0f;
            const bool stroke = s.stroke.kind != pk::kNone && s.strokeOpacity > 0.0f && s.strokeWidth > 0.0f;
            if (!fill && !stroke) return;
            auto geometry = PathGeometry(m_factory.get(), s.commands, s.evenOdd);
            if (!geometry) return;
            const D2D1_MATRIX_3X2_F transform = ToMatrix(s.transform) * root;
            m_ctx->SetTransform(transform);
            if (fill)
            {
                if (auto brush = PaintBrush(s.fill, s.fillOpacity, transform)) m_ctx->FillGeometry(geometry.get(), brush.get());
            }
            if (stroke)
            {
                auto brush = PaintBrush(s.stroke, s.strokeOpacity, transform);
                if (!brush) return;
                namespace ck = mason_svg_buffer::cap;
                namespace jk = mason_svg_buffer::join;
                const auto cap = s.cap == ck::kRound ? D2D1_CAP_STYLE_ROUND : s.cap == ck::kSquare ? D2D1_CAP_STYLE_SQUARE : D2D1_CAP_STYLE_FLAT;
                const auto join = s.join == jk::kRound ? D2D1_LINE_JOIN_ROUND : s.join == jk::kBevel ? D2D1_LINE_JOIN_BEVEL : D2D1_LINE_JOIN_MITER_OR_BEVEL;
                // Direct2D measures dashes in stroke widths.
                std::vector<float> dashes;
                for (float d : s.dashes) dashes.push_back(d / s.strokeWidth);
                const auto props = D2D1::StrokeStyleProperties1(cap, cap, dashes.empty() ? D2D1_CAP_STYLE_FLAT : cap, join, s.miterLimit,
                    dashes.empty() ? D2D1_DASH_STYLE_SOLID : D2D1_DASH_STYLE_CUSTOM, s.dashOffset / s.strokeWidth);
                winrt::com_ptr<ID2D1Factory1> factory1 = m_factory.try_as<ID2D1Factory1>();
                winrt::com_ptr<ID2D1StrokeStyle1> style;
                if (factory1) factory1->CreateStrokeStyle(props, dashes.empty() ? nullptr : dashes.data(), static_cast<UINT32>(dashes.size()), style.put());
                m_ctx->DrawGeometry(geometry.get(), brush.get(), s.strokeWidth, style.get());
            }
        }

        void DrawImage(Image const& image, D2D1_MATRIX_3X2_F const& root)
        {
            if (!image.decoded)
            {
                image.raster = DecodeRaster(image.href);
                image.decoded = true;
            }
            if (!image.raster) return;
            const float iw = static_cast<float>(image.raster->width), ih = static_cast<float>(image.raster->height);
            // An auto side keeps the image's aspect ratio.
            const float w = !std::isnan(image.width) ? image.width : !std::isnan(image.height) ? image.height * iw / ih : iw;
            const float h = !std::isnan(image.height) ? image.height : !std::isnan(image.width) ? image.width * ih / iw : ih;
            Document box;
            box.width = iw;
            box.height = ih;
            box.hasViewBox = true;
            box.viewBox[2] = iw;
            box.viewBox[3] = ih;
            box.alignX = image.alignX;
            box.alignY = image.alignY;
            box.slice = image.slice;
            const D2D1_MATRIX_3X2_F placed = D2D1::Matrix3x2F::Translation(image.x, image.y) * ToMatrix(image.transform) * root;
            winrt::com_ptr<ID2D1Bitmap> bitmap;
            const auto props = D2D1::BitmapProperties(D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED));
            if (FAILED(m_ctx->CreateBitmap(D2D1::SizeU(image.raster->width, image.raster->height), image.raster->pixels.data(), image.raster->width * 4,
                    props, bitmap.put())))
                return;
            m_ctx->SetTransform(placed);
            if (image.slice) m_ctx->PushAxisAlignedClip(D2D1::RectF(0.0f, 0.0f, w, h), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            m_ctx->SetTransform(ToMatrix(box.ViewportTransform(w, h)) * placed);
            m_ctx->DrawBitmap(bitmap.get(), D2D1::RectF(0.0f, 0.0f, iw, ih), (std::clamp)(image.opacity, 0.0f, 1.0f), D2D1_INTERPOLATION_MODE_LINEAR);
            m_ctx->SetTransform(placed);
            if (image.slice) m_ctx->PopAxisAlignedClip();
        }

        /// Draws `content` through `mask`: the mask is rendered offscreen and becomes the layer's opacity.
        void DrawMasked(Mask const& mask, std::vector<Op> const& content, D2D1_MATRIX_3X2_F const& root)
        {
            winrt::com_ptr<ID2D1BitmapRenderTarget> rt;
            if (FAILED(m_ctx->CreateCompatibleRenderTarget(rt.put()))) return;
            auto maskCtx = rt.try_as<ID2D1DeviceContext>();
            if (!maskCtx) return;
            rt->BeginDraw();
            rt->Clear(D2D1::ColorF(0, 0, 0, 0));
            rt->SetTransform(root);
            Renderer(maskCtx.get(), m_current).Draw(mask.ops);
            if (FAILED(rt->EndDraw())) return;
            winrt::com_ptr<ID2D1Bitmap> bitmap;
            if (FAILED(rt->GetBitmap(bitmap.put()))) return;
            winrt::com_ptr<ID2D1Image> coverage = bitmap;
            if (mask.luminance)
            {
                winrt::com_ptr<ID2D1Effect> effect;
                if (SUCCEEDED(m_ctx->CreateEffect(CLSID_D2D1LuminanceToAlpha, effect.put())))
                {
                    effect->SetInput(0, bitmap.get());
                    winrt::com_ptr<ID2D1Image> output;
                    effect->GetOutput(output.put());
                    if (output) coverage = output;
                }
            }
            // The mask was drawn in target space; the layer's brush is read in root user space.
            D2D1::Matrix3x2F toRoot(root._11, root._12, root._21, root._22, root._31, root._32);
            if (!toRoot.Invert()) return;
            const D2D1_SIZE_F size = bitmap->GetSize();
            winrt::com_ptr<ID2D1ImageBrush> brush;
            if (FAILED(m_ctx->CreateImageBrush(coverage.get(), D2D1::ImageBrushProperties(D2D1::RectF(0.0f, 0.0f, size.width, size.height)),
                    D2D1::BrushProperties(1.0f, toRoot), brush.put())))
                return;
            auto region = ClipGeometry(m_factory.get(), mask.region);
            m_ctx->SetTransform(root);
            m_ctx->PushLayer(D2D1::LayerParameters1(D2D1::InfiniteRect(), region.get(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1::IdentityMatrix(), 1.0f,
                                 brush.get()),
                nullptr);
            Draw(content);
            m_ctx->PopLayer();
        }
    };

    /// Draws `doc` to fill a `size` box at the context's transform; `currentColor` paints use `currentColor`.
    inline void Draw(ID2D1DeviceContext* ctx, Document const& doc, D2D1_SIZE_F size, uint32_t currentColor)
    {
        if (size.width <= 0.0f || size.height <= 0.0f || doc.width <= 0.0f || doc.height <= 0.0f || doc.ops.empty()) return;
        D2D1_MATRIX_3X2_F base;
        ctx->GetTransform(&base);
        ctx->SetTransform(ToMatrix(doc.ViewportTransform(size.width, size.height)) * base);
        Renderer(ctx, currentColor).Draw(doc.ops);
        ctx->SetTransform(base);
    }
}
