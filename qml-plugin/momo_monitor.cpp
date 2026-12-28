#include "momo_monitor.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMetaObject>
#include <QTimer>

namespace {
QByteArray takeRustString(char *ptr)
{
    if (!ptr) {
        return {};
    }
    QByteArray out(ptr);
    momo_string_free(ptr);
    return out;
}
} // namespace

MomoMonitor::MomoMonitor(QObject *parent)
    : QObject(parent)
    , m_handle(momo_engine_new())
{
    if (m_handle) {
        momo_engine_set_callback(m_handle, &MomoMonitor::onEngineUpdate, this);
        // Wait briefly for QML's initial configJson binding before starting the
        // poller thread so saved user preferences apply on the very first snapshot.
        QTimer::singleShot(150, this, [this]() {
            if (m_handle && !m_started) {
                m_started = true;
                momo_engine_start(m_handle);
            }
        });
    }
}

MomoMonitor::~MomoMonitor()
{
    // Stop joins the Rust worker thread synchronously so onEngineUpdate
    // can never fire after this point.
    if (m_handle) {
        momo_engine_stop(m_handle);
        momo_engine_free(m_handle);
        m_handle = nullptr;
    }
}

void MomoMonitor::onEngineUpdate(void *userData)
{
    auto *self = static_cast<MomoMonitor *>(userData);
    if (!self || !self->m_handle) {
        return;
    }

    const QByteArray compactJson = takeRustString(momo_engine_get_compact_json(self->m_handle));
    const QByteArray popupJson = takeRustString(momo_engine_get_popup_json(self->m_handle));
    const QByteArray hardwareJson = takeRustString(momo_engine_get_hardware_json(self->m_handle));

    QMetaObject::invokeMethod(
        self,
        [self, compactJson, popupJson, hardwareJson]() {
            self->applySnapshot(compactJson, popupJson, hardwareJson);
        },
        Qt::QueuedConnection);
}

void MomoMonitor::applySnapshot(const QByteArray &compactJson,
                                const QByteArray &popupJson,
                                const QByteArray &hardwareJson)
{
    if (!compactJson.isEmpty()) {
        const QJsonDocument doc = QJsonDocument::fromJson(compactJson);
        if (doc.isArray()) {
            m_compactItems = doc.array().toVariantList();
        }
    }

    if (!popupJson.isEmpty()) {
        const QJsonDocument doc = QJsonDocument::fromJson(popupJson);
        if (doc.isArray()) {
            m_popupGroups = doc.array().toVariantList();
        }
    }

    if (!hardwareJson.isEmpty() && hardwareJson != m_lastHardwareRaw) {
        const QJsonDocument doc = QJsonDocument::fromJson(hardwareJson);
        if (doc.isObject()) {
            m_lastHardwareRaw = hardwareJson;
            m_hardwareInfo = doc.object().toVariantMap();
            emit hardwareChanged();
        }
    }

    m_ready = true;
    emit snapshotChanged();
}

void MomoMonitor::setPopupOpen(bool open)
{
    if (m_popupOpen == open) {
        return;
    }
    m_popupOpen = open;
    if (m_handle) {
        momo_engine_set_popup_open(m_handle, open);
    }
    emit popupOpenChanged();
}

void MomoMonitor::setConfigJson(const QString &json)
{
    if (m_configJson == json && m_started) {
        return;
    }
    m_configJson = json;
    if (m_handle) {
        const QByteArray utf8 = json.toUtf8();
        momo_engine_configure(m_handle, utf8.constData());
        if (!m_started && !json.isEmpty()) {
            m_started = true;
            momo_engine_start(m_handle);
        }
    }
    emit configJsonChanged();
}

void MomoMonitor::rescan()
{
    if (m_handle) {
        momo_engine_rescan(m_handle);
    }
}

void MomoMonitor::refreshNow()
{
    if (m_handle) {
        momo_engine_refresh_now(m_handle);
    }
}

QString MomoMonitor::loadProfilesJson() const
{
    return QString::fromUtf8(takeRustString(momo_profiles_load_json()));
}

bool MomoMonitor::saveProfilesJson(const QString &json) const
{
    const QByteArray utf8 = json.toUtf8();
    return momo_profiles_save_json(utf8.constData());
}

void MomoMonitor::openSystemMonitor() const
{
    momo_launch_system_monitor();
}
