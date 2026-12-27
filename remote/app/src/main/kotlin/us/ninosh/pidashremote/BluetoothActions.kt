package us.ninosh.pidashremote

/** One button on a device: its word, the `action` the Pi is sent, and the question asked first when it destroys something. */
internal class DeviceAction(val label: String, val action: String, val confirm: String? = null)

/** The scan lengths offered, in seconds. */
internal val SCAN_SECONDS = listOf(5, 10, 15)

/** The buttons a device's state allows: a device that is not paired yet can be paired; forgetting always asks. */
internal fun deviceActions(d: BluetoothModel.Device): List<DeviceAction> {
    val link = if (d.connected) DeviceAction("Disconnect", "disconnect") else DeviceAction("Connect", "connect")
    val trust = if (d.trusted) DeviceAction("Untrust", "untrust") else DeviceAction("Trust", "trust")
    val remove = DeviceAction("Remove", "remove", "Forget ${d.title()}?")
    return if (d.paired) listOf(link, trust, remove) else listOf(link, DeviceAction("Pair", "pair"), trust, remove)
}
