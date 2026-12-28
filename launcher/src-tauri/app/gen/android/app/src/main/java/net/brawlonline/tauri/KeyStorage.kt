package net.brawlonline.tauri

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Log
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.UnrecoverableKeyException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Seals the stored sign-ins with an AES-256 key that the Android Keystore made and never gives out. The Rust side calls
 * it from any thread (app/src/mobile/android/key_storage.rs). Sealed: the 12-byte IV, then AES-GCM's text and tag.
 */
object KeyStorage {
  private const val TAG = "BrawlOnline"
  private const val STORE = "AndroidKeyStore"
  private const val ALIAS = "sessions"
  private const val CIPHER = "AES/GCM/NoPadding"
  private const val IV_BYTES = 12
  private const val TAG_BITS = 128

  @JvmStatic
  fun isAvailable(): Boolean = attempt("the key") { key() } != null

  @JvmStatic
  fun seal(plain: ByteArray): ByteArray? = attempt("seal") {
    val cipher = Cipher.getInstance(CIPHER)
    cipher.init(Cipher.ENCRYPT_MODE, key())
    cipher.iv + cipher.doFinal(plain)
  }

  @JvmStatic
  fun open(sealed: ByteArray): ByteArray? = attempt("open") {
    if (sealed.size <= IV_BYTES) throw GeneralSecurityException("${sealed.size} bytes are no sealed text")
    val cipher = Cipher.getInstance(CIPHER)
    cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, sealed, 0, IV_BYTES))
    cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES)
  }

  /** The Keystore's errors are checked and unchecked ones (ProviderException): none may reach the Rust side. */
  private fun <T> attempt(what: String, work: () -> T): T? = try {
    work()
  } catch (e: Exception) {
    Log.e(TAG, "KeyStorage: $what failed", e)
    null
  }

  @Synchronized
  private fun key(): SecretKey {
    val store = KeyStore.getInstance(STORE).apply { load(null) }
    try {
      (store.getKey(ALIAS, null) as SecretKey?)?.let { return it }
    } catch (e: UnrecoverableKeyException) {
      forget(store, e)
    } catch (e: KeyPermanentlyInvalidatedException) {
      forget(store, e)
    }
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE).run {
      init(
        KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
          .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
          .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
          .setKeySize(256)
          .build()
      )
      generateKey()
    }
  }

  /** A key that is lost for good makes way for a new one: what it sealed asks for a new sign-in. */
  private fun forget(store: KeyStore, why: Exception) {
    Log.w(TAG, "KeyStorage: the key is lost, a new one is made", why)
    store.deleteEntry(ALIAS)
  }
}
