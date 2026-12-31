#include "highlighter.h"

#include <QtCore/QRegularExpression>
#include <QtGui/QColor>
#include <QtGui/QSyntaxHighlighter>
#include <QtGui/QTextBlock>
#include <QtGui/QTextDocument>
#include <QtQuick/QQuickTextDocument>

namespace {

class Highlighter : public QSyntaxHighlighter {
public:
    using QSyntaxHighlighter::QSyntaxHighlighter;

    QColor quiet, link, code;

private:
    /// Whether a line further down ends the code that begins here, with at least one in between.
    bool isClosed(int length) const
    {
        static const QRegularExpression end(QStringLiteral(R"(^(`{3,})\s*$)"));
        const auto first = currentBlock().next();
        for (auto block = first; block.isValid(); block = block.next()) {
            const auto match = end.match(block.text());
            if (match.hasMatch() && match.capturedLength(1) >= length)
                return block != first;
        }
        return false;
    }

protected:
    void highlightBlock(const QString &text) override
    {
        static const QRegularExpression inlines(QStringLiteral(
            R"((\*\*\*)[^*]+(\*\*\*)|(\*\*)[^*]+(\*\*)|(~~)[^~]+(~~)|(\*)[^*]+(\*)|(`)[^`]+(`)|(\[)[^\]]+(\]\([^)\s]*\)))"));
        static const QRegularExpression start(QStringLiteral(R"(^(#{1,6} |> |\s*(?:[-*+]|\d+[.)]) ))"));
        static const QRegularExpression fence(QStringLiteral(R"(^(`{3,})([^`]*)$)"));

        QTextCharFormat marks, block;
        marks.setForeground(quiet);
        block.setBackground(code);
        block.setFontFamilies({QStringLiteral("monospace")});

        // Inside of code, the state is how many ` began it, twice, and one more if a line below ends it.
        const int state = previousBlockState();
        const auto ticks = fence.match(text);
        const bool begins = state < 0 && ticks.hasMatch();
        const bool ends = state >= 0 && ticks.hasMatch() && ticks.capturedLength(1) >= state / 2
            && ticks.capturedView(2).trimmed().isEmpty();
        if (begins || state >= 0) {
            const int length = begins ? int(ticks.capturedLength(1)) : state / 2;
            const bool isBox = begins ? isClosed(length) : state % 2 == 1;
            setCurrentBlockState(ends ? -1 : length * 2 + (isBox ? 1 : 0));
            if (isBox) {
                // The window draws the box, and these lines are its edges.
                block.clearBackground();
                marks.setProperty(QTextFormat::FontPixelSize, 11);
                marks.setForeground(Qt::transparent);
            }
            setFormat(0, int(text.length()), begins || ends ? marks : block);
            return;
        }
        setCurrentBlockState(-1);

        const auto opening = start.match(text);
        if (opening.hasMatch()) {
            QTextCharFormat line;
            if (text.startsWith(QLatin1Char('#')))
                line.setFontWeight(QFont::DemiBold);
            else if (text.startsWith(QLatin1Char('>')))
                line.setFontItalic(true);
            setFormat(0, text.length(), line);
            setFormat(0, opening.capturedLength(), marks);
        }

        for (auto it = inlines.globalMatch(text, opening.capturedLength()); it.hasNext();) {
            const auto match = it.next();
            // Each kind of markup has two groups: its opening and its closing marks.
            int group = 1;
            while (match.capturedStart(group) < 0)
                group += 2;
            QTextCharFormat inner = format(int(match.capturedStart()));
            switch (group) {
            case 1: inner.setFontItalic(true); [[fallthrough]];
            case 3: inner.setFontWeight(QFont::Bold); break;
            case 5: inner.setFontStrikeOut(true); break;
            case 7: inner.setFontItalic(true); break;
            case 9: inner = block; break;
            default:
                inner.setForeground(link);
                inner.setFontUnderline(true);
            }
            const int from = int(match.capturedEnd(group)), to = int(match.capturedStart(group + 1));
            setFormat(int(match.capturedStart()), from - int(match.capturedStart()), marks);
            setFormat(from, to - from, inner);
            setFormat(to, int(match.capturedEnd()) - to, marks);
        }
    }
};

} // namespace

void highlight_markdown(QObject *document, const QString &quiet, const QString &link, const QString &code)
{
    auto *area = qobject_cast<QQuickTextDocument *>(document);
    if (!area)
        return;
    Highlighter *highlighter = nullptr;
    for (QObject *child : area->textDocument()->children()) {
        if ((highlighter = dynamic_cast<Highlighter *>(child)))
            break;
    }
    if (!highlighter)
        highlighter = new Highlighter(area->textDocument());
    highlighter->quiet = QColor(quiet);
    highlighter->link = QColor(link);
    highlighter->code = QColor(code);
    highlighter->rehighlight();
}
