package stream.zap.glass

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import org.json.JSONObject
import java.util.UUID
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

object SignerBridge {
    internal val pending = ConcurrentHashMap<String, CompletableFuture<Bundle>>()

    private fun resolve(context: Context, wanted: String): String {
        if (wanted.isNotEmpty()) return wanted
        val probe = Intent(Intent.ACTION_VIEW, Uri.parse("nostrsigner:"))
        val found = context.packageManager
            .queryIntentActivities(probe, PackageManager.MATCH_ALL)
            .map { it.activityInfo.packageName }
            .distinct()
        return when (found.size) {
            0 -> throw IllegalStateException("no NIP-55 signer app is installed")
            1 -> found[0]
            else -> throw IllegalStateException(
                "several signer apps are installed, pick one: " + found.joinToString(", "),
            )
        }
    }

    @JvmStatic
    fun request(
        context: Context,
        wanted: String,
        type: String,
        payload: String,
        currentUser: String,
        peer: String,
        timeoutSecs: Long,
    ): String {
        val out = JSONObject()
        try {
            val pkg = resolve(context, wanted)
            out.put("package", pkg)
            val id = UUID.randomUUID().toString()
            val forward = Intent(Intent.ACTION_VIEW, Uri.parse("nostrsigner:" + Uri.encode(payload))).apply {
                setPackage(pkg)
                putExtra("type", type)
                putExtra("id", id)
                if (currentUser.isNotEmpty()) putExtra("current_user", currentUser)
                if (peer.isNotEmpty()) putExtra("pubKey", peer)
                addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            }
            val future = CompletableFuture<Bundle>()
            pending[id] = future
            try {
                val trampoline = Intent(context, SignerActivity::class.java).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    putExtra("forward", forward)
                    putExtra("id", id)
                }
                context.startActivity(trampoline)
                val reply = future.get(timeoutSecs, TimeUnit.SECONDS)
                for (name in listOf("result", "event", "signature", "rejected")) {
                    reply.getString(name)?.let { out.put(name, it) }
                }
            } finally {
                pending.remove(id)
            }
        } catch (e: TimeoutException) {
            out.put("error", "the signer app did not answer in $timeoutSecs seconds (auth.signer_timeout_secs)")
        } catch (e: ExecutionException) {
            out.put("error", e.cause?.message ?: "the signer app failed")
        } catch (e: Exception) {
            out.put("error", e.message ?: e.javaClass.simpleName)
        }
        return out.toString()
    }
}

class SignerActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return
        val forward = intent.getParcelableExtra<Intent>("forward")
        val id = intent.getStringExtra("id")
        try {
            startActivityForResult(forward, 1)
        } catch (e: Exception) {
            SignerBridge.pending[id]?.completeExceptionally(e)
            finish()
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        val future = SignerBridge.pending[intent.getStringExtra("id")]
        if (resultCode == RESULT_OK && data != null) {
            future?.complete(data.extras ?: Bundle())
        } else {
            future?.completeExceptionally(IllegalStateException("the signer app refused the request"))
        }
        finish()
    }
}
