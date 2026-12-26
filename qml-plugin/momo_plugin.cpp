#include "momo_plugin.h"
#include "momo_monitor.h"

#include <qqml.h>

void MomoQmlPlugin::registerTypes(const char *uri)
{
    qmlRegisterType<MomoMonitor>(uri, 1, 0, "MomoMonitor");
}
