package io.github.vito_lin_dev.rclinc

import java.net.InetAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class NetworkTest {
    private fun written(address: String) = nameserver(InetAddress.getByName(address))

    @Test
    fun nameserversAreWrittenTheWayRustReadsThem() {
        assertEquals("192.0.2.1:53", written("192.0.2.1"))
        assertEquals("[2001:db8:0:0:0:0:0:1]:53", written("2001:db8::1"))
        assertNull(written("fe80::1"))
    }
}
