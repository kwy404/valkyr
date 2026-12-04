@tool
extends EditorPlugin

func _enter_tree() -> void:
	add_autoload_singleton("Valkyr", "res://addons/valkyr/valkyr.gd")

func _exit_tree() -> void:
	remove_autoload_singleton("Valkyr")
