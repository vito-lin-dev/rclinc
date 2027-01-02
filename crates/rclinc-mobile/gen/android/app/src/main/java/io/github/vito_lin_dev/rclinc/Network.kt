package io.github.vito_lin_dev.rclinc

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.util.Log
import java.net.Inet6Address
import java.net.InetAddress
import org.json.JSONArray
import org.json.JSONObject

/** Follows which network the phone uses. The part in Rust cannot find that out. */
internal class NetworkWatch(context: Context, private val changed: () -> Unit) {
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)

    /** The one in use, or nothing. */
    @Volatile
    private var present: JSONObject? = null
    private var links: LinkProperties? = null
    private var abilities: NetworkCapabilities? = null

    fun start() {
        connectivity.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                links = null
                abilities = null
            }

            override fun onLinkPropertiesChanged(network: Network, now: LinkProperties) {
                links = now
                update()
            }

            override fun onCapabilitiesChanged(network: Network, now: NetworkCapabilities) {
                abilities = now
                update()
            }

            override fun onLost(network: Network) {
                links = null
                abilities = null
                update()
            }
        })
    }

    fun describe(): JSONObject? = present

    /** Many changes are only about how strong a signal is. */
    private fun update() {
        val links = links
        val abilities = abilities
        val now = if (links == null || abilities == null) null else describe(links, abilities)
        if (now?.toString() != present?.toString()) {
            present = now
            changed()
        }
    }

    private fun describe(links: LinkProperties, abilities: NetworkCapabilities) = JSONObject()
        .put("kind", kind(abilities))
        .put("vpn", !abilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN))
        .put("metered", !abilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED))
        .put("nameservers", JSONArray(links.dnsServers.mapNotNull { nameserver(it) }))
        .put("addresses", JSONArray(links.linkAddresses.map { it.toString() }.sorted()))

    private fun kind(abilities: NetworkCapabilities) = when {
        abilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
        abilities.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> "ethernet"
        abilities.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "cellular"
        else -> "other"
    }
}

/**
 * Where the part in Rust can ask for names. An address that is only valid together with an
 * interface means nothing there; others take its place.
 */
internal fun nameserver(address: InetAddress): String? = when {
    address.isLinkLocalAddress -> null
    address is Inet6Address -> "[${address.hostAddress}]:53"
    else -> "${address.hostAddress}:53"
}

/**
 * While this is held, the phone also takes what is sent to all devices in the local network. That
 * is how devices find each other, and it costs some power.
 */
internal class Ears(context: Context) {
    private val lock = context.getSystemService(WifiManager::class.java)
        ?.createMulticastLock("rclinc")

    val areOpen: Boolean get() = lock?.isHeld == true

    /** As many times as [close]. */
    fun open() = attempt { lock?.acquire() }

    fun close() = attempt { if (areOpen) lock?.release() }

    private fun attempt(work: () -> Unit) = try {
        work()
    } catch (problem: UnsupportedOperationException) {
        // The system has a limit for all apps together.
        Log.w(TAG, "cannot listen to all devices: $problem")
        Unit
    } catch (problem: SecurityException) {
        Log.w(TAG, "may not listen to all devices: $problem")
        Unit
    }
}
