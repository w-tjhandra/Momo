#ifndef MOMO_MONITOR_H
#define MOMO_MONITOR_H

#include <QObject>
#include <QString>
#include <QVariantList>
#include <QVariantMap>

#include "momo_ffi.h"

class MomoMonitor : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList compactItems READ compactItems NOTIFY snapshotChanged)
    Q_PROPERTY(QVariantList popupGroups READ popupGroups NOTIFY snapshotChanged)
    Q_PROPERTY(QVariantMap hardwareInfo READ hardwareInfo NOTIFY hardwareChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY snapshotChanged)
    Q_PROPERTY(bool popupOpen READ popupOpen WRITE setPopupOpen NOTIFY popupOpenChanged)
    Q_PROPERTY(QString configJson READ configJson WRITE setConfigJson NOTIFY configJsonChanged)

public:
    explicit MomoMonitor(QObject *parent = nullptr);
    ~MomoMonitor() override;

    QVariantList compactItems() const { return m_compactItems; }
    QVariantList popupGroups() const { return m_popupGroups; }
    QVariantMap hardwareInfo() const { return m_hardwareInfo; }
    bool ready() const { return m_ready; }
    bool popupOpen() const { return m_popupOpen; }
    QString configJson() const { return m_configJson; }

    void setPopupOpen(bool open);
    void setConfigJson(const QString &json);

    Q_INVOKABLE void rescan();
    Q_INVOKABLE void refreshNow();
    Q_INVOKABLE QString loadProfilesJson() const;
    Q_INVOKABLE bool saveProfilesJson(const QString &json) const;
    Q_INVOKABLE void openSystemMonitor() const;

signals:
    void snapshotChanged();
    void hardwareChanged();
    void popupOpenChanged();
    void configJsonChanged();

private:
    static void onEngineUpdate(void *userData);
    void applySnapshot(const QByteArray &compactJson,
                       const QByteArray &popupJson,
                       const QByteArray &hardwareJson);

    MomoEngineHandle *m_handle = nullptr;
    QVariantList m_compactItems;
    QVariantList m_popupGroups;
    QVariantMap m_hardwareInfo;
    bool m_ready = false;
    bool m_started = false;
    bool m_popupOpen = false;
    QString m_configJson;
    QByteArray m_lastHardwareRaw;
};

#endif // MOMO_MONITOR_H
