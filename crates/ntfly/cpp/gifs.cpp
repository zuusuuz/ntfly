#include "gifs.h"

#include <QtNetwork/QNetworkAccessManager>
#include <QtNetwork/QNetworkReply>
#include <QtQml/QQmlNetworkAccessManagerFactory>

#include <cstring>

namespace {

/// An answer that can be read more than once. Qt keeps only the current picture of a GIF, and has to read the file
/// again for each round, which an ordinary answer does not allow: the GIF would stop after the first.
class Rereadable : public QNetworkReply
{
public:
    Rereadable(QNetworkReply *answer, QObject *parent) : QNetworkReply(parent), answer(answer)
    {
        answer->setParent(this);
        setRequest(answer->request());
        setOperation(answer->operation());
        setUrl(answer->url());
        open(QIODevice::ReadOnly);
        connect(answer, &QNetworkReply::downloadProgress, this, &QNetworkReply::downloadProgress);
        connect(answer, &QNetworkReply::finished, this, [this] { finish(); });
    }

    void abort() override
    {
        if (answer)
            answer->abort();
    }
    bool isSequential() const override { return false; }
    qint64 size() const override { return bytes.size(); }

protected:
    qint64 readData(char *to, qint64 most) override
    {
        const qint64 count = qMin(most, bytes.size() - pos());
        if (count <= 0)
            return -1;
        std::memcpy(to, bytes.constData() + pos(), size_t(count));
        return count;
    }

private:
    void finish()
    {
        bytes = answer->readAll();
        // It may have been sent on to another address.
        setUrl(answer->url());
        for (const auto &header : answer->rawHeaderPairs())
            setRawHeader(header.first, header.second);
        for (const auto code : { QNetworkRequest::HttpStatusCodeAttribute, QNetworkRequest::HttpReasonPhraseAttribute })
            setAttribute(code, answer->attribute(code));
        const NetworkError problem = answer->error();
        if (problem != NoError)
            setError(problem, answer->errorString());
        answer->deleteLater();
        answer = nullptr;
        setFinished(true);
        if (problem != NoError)
            emit errorOccurred(problem);
        emit finished();
    }

    QNetworkReply *answer;
    QByteArray bytes;
};

class Network : public QNetworkAccessManager
{
public:
    using QNetworkAccessManager::QNetworkAccessManager;

protected:
    QNetworkReply *createRequest(Operation operation, const QNetworkRequest &request, QIODevice *data) override
    {
        QNetworkReply *answer = QNetworkAccessManager::createRequest(operation, request, data);
        const QUrl url = request.url();
        const bool gif = operation == GetOperation && url.host().endsWith(QLatin1String(".giphy.com"))
            && url.path().endsWith(QLatin1String(".gif"), Qt::CaseInsensitive);
        return gif ? new Rereadable(answer, this) : answer;
    }
};

class Networks : public QQmlNetworkAccessManagerFactory
{
public:
    QNetworkAccessManager *create(QObject *parent) override { return new Network(parent); }
};

} // namespace

void let_gifs_loop(QQmlApplicationEngine &engine)
{
    // The engine does not take it over, and uses it until its end.
    static Networks networks;
    engine.setNetworkAccessManagerFactory(&networks);
}
