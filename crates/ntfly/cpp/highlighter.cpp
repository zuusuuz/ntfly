#include "highlighter.h"

#include <QtCore/QRegularExpression>
#include <QtGui/QColor>
#include <QtGui/QSyntaxHighlighter>
#include <QtGui/QTextDocument>
#include <QtQuick/QQuickTextDocument>

namespace {

class Highlighter : public QSyntaxHighlighter {
public:
    using QSyntaxHighlighter::QSyntaxHighlighter;

    QColor quiet, link, code;

protected:
    void highlightBlock(const QString &text) override
    {
        static const QRegularExpression inlines(QStringLiteral(
            R"((\*\*)[^*]+(\*\*)|(~~)[^~]+(~~)|(\*)[^*]+(\*)|(`)[^`]+(`)|(\[)[^\]]+(\]\([^)\s]*\)))"));
        static const QRegularExpression start(QStringLiteral(R"(^(#{1,6} |> |\s*(?:[-*+]|\d+[.)]) ))"));
        enum { Outside = -1, InCodeBlock = 1 };

        QTextCharFormat marks, block;
        marks.setForeground(quiet);
        block.setBackground(code);
        block.setFontFamilies({QStringLiteral("monospace")});

        const bool fence = text.startsWith(QLatin1String("```"));
        const bool inside = previousBlockState() == InCodeBlock;
        setCurrentBlockState(inside != fence ? InCodeBlock : Outside);
        if (fence || inside) {
            setFormat(0, text.length(), fence ? marks : block);
            return;
        }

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
            case 1: inner.setFontWeight(QFont::Bold); break;
            case 3: inner.setFontStrikeOut(true); break;
            case 5: inner.setFontItalic(true); break;
            case 7: inner = block; break;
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
