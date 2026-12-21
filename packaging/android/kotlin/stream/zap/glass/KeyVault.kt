package stream.zap.glass

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

object KeyVault {
    private const val PROVIDER = "AndroidKeyStore"
    private const val ALIAS = "zap-glass-vault"
    private const val TRANSFORM = "AES/GCM/NoPadding"
    private const val TAG_BITS = 128
    private const val IV_BYTES = 12

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(PROVIDER).apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(
            ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
        generator.init(spec)
        return generator.generateKey()
    }

    private fun file(context: Context, account: String): File {
        require(account.isNotEmpty() && account.all { it.isLetterOrDigit() || it == '-' || it == '_' }) {
            "bad account name"
        }
        val dir = File(context.filesDir, "vault")
        dir.mkdirs()
        return File(dir, "$account.bin")
    }

    @JvmStatic
    fun put(context: Context, account: String, secret: String) {
        val cipher = Cipher.getInstance(TRANSFORM)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.doFinal(secret.toByteArray(Charsets.UTF_8))
        val target = file(context, account)
        val staging = File(target.path + ".new")
        staging.writeBytes(cipher.iv + sealed)
        check(staging.renameTo(target)) { "could not replace the stored secret" }
    }

    @JvmStatic
    fun get(context: Context, account: String): String? {
        val target = file(context, account)
        if (!target.exists()) return null
        val blob = target.readBytes()
        val cipher = Cipher.getInstance(TRANSFORM)
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, blob, 0, IV_BYTES))
        return String(cipher.doFinal(blob, IV_BYTES, blob.size - IV_BYTES), Charsets.UTF_8)
    }

    @JvmStatic
    fun delete(context: Context, account: String) {
        file(context, account).delete()
    }
}
