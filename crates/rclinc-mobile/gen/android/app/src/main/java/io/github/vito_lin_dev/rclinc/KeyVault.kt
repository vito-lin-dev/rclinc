package io.github.vito_lin_dev.rclinc

import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyInfo
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.ProviderException
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec

/**
 * Makes the key of this device unreadable for everybody but this app on this phone (S32). The
 * Keystore never gives away what it uses for that, and no backup contains it.
 */
internal object KeyVault {
    private const val STORE = "AndroidKeyStore"
    private const val ALIAS = "identity"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val TAG_BITS = 128

    /** The system no longer has what it needs, and never will again. */
    class Lost(message: String) : Exception(message)

    /** Returns the length of the nonce, the nonce, and the secret with its proof. */
    fun seal(secret: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, create())
        val nonce = cipher.iv
        return byteArrayOf(nonce.size.toByte()) + nonce + cipher.doFinal(secret)
    }

    fun unseal(sealed: ByteArray): ByteArray {
        val length = sealed.firstOrNull()?.toInt() ?: 0
        if (length <= 0 || sealed.size <= 1 + length) {
            throw Lost("the file is damaged")
        }
        val key = find() ?: throw Lost("the Keystore has no key")
        val cipher = Cipher.getInstance(TRANSFORMATION)
        try {
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, sealed, 1, length))
            return cipher.doFinal(sealed, 1 + length, sealed.size - 1 - length)
        } catch (problem: KeyPermanentlyInvalidatedException) {
            throw Lost(problem.toString())
        } catch (problem: AEADBadTagException) {
            throw Lost(problem.toString())
        }
    }

    /** What keeps it, for the page "Check". */
    fun level(): String = try {
        when (val key = find()) {
            null -> "none"
            else -> {
                val factory = SecretKeyFactory.getInstance(key.algorithm, STORE)
                level(factory.getKeySpec(key, KeyInfo::class.java) as KeyInfo)
            }
        }
    } catch (problem: GeneralSecurityException) {
        "unknown"
    } catch (problem: ProviderException) {
        "unknown"
    } catch (problem: IOException) {
        "unknown"
    }

    @Suppress("DEPRECATION") // there is nothing else before Android 12
    private fun level(info: KeyInfo): String = when {
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S ->
            if (info.isInsideSecureHardware) "hardware" else "software"
        info.securityLevel == KeyProperties.SECURITY_LEVEL_STRONGBOX -> "strongbox"
        info.securityLevel == KeyProperties.SECURITY_LEVEL_TRUSTED_ENVIRONMENT -> "tee"
        info.securityLevel == KeyProperties.SECURITY_LEVEL_SOFTWARE -> "software"
        else -> "unknown"
    }

    /** Only for a test of what happens then. */
    fun forget() = store().deleteEntry(ALIAS)

    private fun store(): KeyStore = KeyStore.getInstance(STORE).apply { load(null) }

    private fun find(): SecretKey? = store().getKey(ALIAS, null) as SecretKey?

    /** Takes the place of the one before, which belonged to a device that is no more. */
    private fun create(): SecretKey {
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val wanted = KeyGenParameterSpec.Builder(ALIAS, purposes)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .build()
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE)
        generator.init(wanted)
        return generator.generateKey()
    }
}
