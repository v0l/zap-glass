package stream.zap.glass

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import java.io.File
import java.util.UUID
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap

object PickerBridge {
    internal val pending = ConcurrentHashMap<String, CompletableFuture<Uri?>>()

    @JvmStatic
    fun pick(context: Context, types: String, directory: String): String = answer {
        val id = UUID.randomUUID().toString()
        val future = CompletableFuture<Uri?>()
        pending[id] = future
        val uri = try {
            val trampoline = Intent(context, PickerActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                putExtra("types", types.split(",").toTypedArray())
                putExtra("id", id)
            }
            context.startActivity(trampoline)
            future.get()
        } finally {
            pending.remove(id)
        }
        if (uri == null) {
            put("cancelled", true)
        } else {
            put("path", copy(context, uri, File(directory)).absolutePath)
        }
    }

    private fun copy(context: Context, uri: Uri, directory: File): File {
        val columns = arrayOf(OpenableColumns.DISPLAY_NAME)
        val shown = context.contentResolver.query(uri, columns, null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }
        val name = shown?.let { File(it).name }?.takeIf { it.isNotEmpty() && it != "." && it != ".." }
        val target = File(directory, name ?: "picked")
        val input = checkNotNull(context.contentResolver.openInputStream(uri)) { "the picked file cannot be opened" }
        input.use { from -> target.outputStream().use { to -> from.copyTo(to) } }
        return target
    }
}

class PickerActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return
        val types = intent.getStringArrayExtra("types") ?: arrayOf("*/*")
        val open = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = types.singleOrNull() ?: "*/*"
            if (types.size > 1) putExtra(Intent.EXTRA_MIME_TYPES, types)
        }
        try {
            startActivityForResult(open, 1)
        } catch (e: Exception) {
            future()?.completeExceptionally(e)
            finish()
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        future()?.complete(if (resultCode == RESULT_OK) data?.data else null)
        finish()
    }

    override fun onDestroy() {
        if (isFinishing) future()?.complete(null)
        super.onDestroy()
    }

    private fun future() = intent.getStringExtra("id")?.let { PickerBridge.pending[it] }
}
