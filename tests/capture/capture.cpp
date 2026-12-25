// Optional Qt generic plugin for the unmodified release executable. No
// application headers, embedded views or data providers belong in this target.
#include <QDir>
#include <QGenericPlugin>
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QTest>
#include <QTimer>

namespace {
QQuickItem *findItem(QQuickItem *parent, const QString &name)
{
    if (parent->objectName() == name)
        return parent;
    for (auto *child : parent->childItems())
        if (auto *item = findItem(child, name))
            return item;
    return nullptr;
}

bool click(QQuickWindow *window, const QString &name)
{
    auto *item = findItem(window->contentItem(), name);
    if (!item || !item->isVisible() || !item->isEnabled())
        return false;
    const auto point = item->mapToScene(item->boundingRect().center()).toPoint();
    QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, point);
    QTest::qWait(180);
    return true;
}

bool capture()
{
    const QString output = qEnvironmentVariable("OMAASUS_CAPTURE");
    if (output.isEmpty() || !QDir(output).exists() || QGuiApplication::platformName() != "offscreen")
        return false;
    QQuickWindow *main = nullptr, *quick = nullptr;
    for (auto *window : QGuiApplication::topLevelWindows()) {
        if (window->objectName() == "main")
            main = qobject_cast<QQuickWindow *>(window);
        if (window->objectName() == "quick")
            quick = qobject_cast<QQuickWindow *>(window);
    }
    if (!main || !quick || !main->isExposed() || quick->isVisible())
        return false;
    const auto *rate = findItem(main->contentItem(), "streamRate");
    if (!rate || !rate->property("text").toString().startsWith("Simulation"))
        return false;
    main->resize(1280, 1024);
    qInfo() << "Qt" << qVersion() << "output" << main->screen()->size()
            << rate->property("text").toString();
    // Let the actual H003 simulation populate history at its normal 2 Hz.
    QTest::qWait(15000);
    if (!click(main, "expandOrQuick") || !quick->isExposed())
        return false;
    const QStringList pages{"Dashboard", "Processor", "Graphics", "Cooling", "ASUS", "Settings"};
    for (int i = 0; i < pages.size(); ++i) {
        for (auto *window : {main, quick}) {
            const QString tab = QString("tab-%1").arg(i);
            if (!click(window, tab) || window->property("page").toInt() != i)
                return false;
            const QString name = QString("%1-%2-%3").arg(window == main ? "Main" : "Quick")
                .arg(i + 1).arg(pages[i]);
            auto *view = findItem(window->contentItem(), "pageScroll");
            if (!view || !window->isExposed())
                return false;
            const qreal height = view->height();
            if (height < 240)
                return false;
            const qreal end = qMax(0., view->property("contentHeight").toDouble() - height);
            const int steps = qCeil(end / (height * .92));
            if (steps > 40)
                return false;
            for (int j = 0; j <= steps; ++j) {
                if (j)
                    view->setProperty("contentY", end * j / steps);
                QTest::qWait(100);
                const QString suffix = j ? QString("-scroll-%1").arg(j, 2, 10, QChar('0')) : QString();
                const QString file = name + suffix + ".png";
                const QImage image = window->grabWindow();
                if (image.isNull() || !image.save(QDir(output).filePath(file)))
                    return false;
                qInfo().noquote() << file << image.size() << "scroll" << view->property("contentY").toDouble();
            }
            view->setProperty("contentY", 0);
        }
    }
    return true;
}
}

class CapturePlugin final : public QGenericPlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QGenericPluginFactoryInterface_iid FILE "capture.json")
public:
    QObject *create(const QString &, const QString &) override
    {
        // Qt owns objects returned by a generic platform plugin.
        auto *runner = new QObject;
        QTimer::singleShot(750, runner, [] { QCoreApplication::exit(capture() ? 0 : 1); });
        return runner;
    }
};

#include "capture.moc"
